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
pub(super) const queue_event: &str = "kernel.virtio_network_probe.queue";
pub(super) const buffers_event: &str = "kernel.virtio_network_probe.buffers";
pub(super) const ready_event: &str = "kernel.virtio_network_probe.ready";
pub(super) const transmit_event: &str = "kernel.virtio_network_probe.transmit";
pub(super) const echo_event: &str = "kernel.virtio_network_probe.echo";
pub(super) const address_event: &str = "kernel.virtio_network_probe.address";
pub(super) const file_event: &str = "kernel.virtio_network_probe.file";

/// The name the backend serves the file under, and the name the kernel asks
/// for. They are the same string in two places, which is what the transfer
/// establishes.
pub(super) const probe_file_name: &str = "probe.bin";

/// The file the backend is given to serve.
///
/// Three blocks' worth and not a whole number of them: a transfer ends with a
/// short block, so a file that divided evenly would end with an empty one and
/// never exercise a partial. The pattern is not random, so that a transfer
/// that dropped or repeated a block produces a different sum rather than a
/// plausible one.
pub(super) fn probe_file_bytes() -> Vec<u8> {
    (0..1500u32).map(|index| (index % 251) as u8).collect()
}

/// The internet checksum of a block of bytes, which is how the kernel reports
/// what it read without carrying the file in a record.
///
/// This is a second implementation of the arithmetic the kernel does, written
/// from the specification rather than copied, so that agreement between them
/// means the file arrived rather than that one function agrees with itself.
pub(super) fn internet_sum(data: &[u8]) -> u16 {
    let mut total: u32 = 0;
    let mut index = 0;
    while index + 1 < data.len() {
        total += u32::from(u16::from_be_bytes([data[index], data[index + 1]]));
        index += 2;
    }
    if index < data.len() {
        total += u32::from(data[index]) << 8;
    }
    while total >> 16 != 0 {
        total = (total & 0xffff) + (total >> 16);
    }
    !(total as u16)
}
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
             ready when nothing has yet driven the queue"
        ));
    }
    if status & failed != 0 {
        return Err(format!(
            "`{probe_event}` left the device failed at status {status:#x}"
        ));
    }
    // Bus mastering is now granted, but only by the gate and only after a
    // queue is in place, so this record is not where it is judged: the queue
    // record below carries the grant and the conditions it must satisfy.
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
         occupies {queue_total} bytes to hold"
    );
    verify_queue(transcript, queue_size, queue_total)
}

/// Check the record for the queue the kernel installed.
///
/// This is the record that matters most, because by the time it is written the
/// device has been granted the means to write to host memory. Every number is
/// recomputed here from the queue size the device reported, so the kernel
/// agreeing with itself proves nothing: the addresses it handed over must be
/// the ones the specification's layout puts at that base.
fn verify_queue(transcript: &str, queue_size: u64, queue_total: u64) -> Result<(), String> {
    let mut seen = None;
    for (index, line) in transcript.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let record = json_parser::new(line).parse_record().map_err(|error| {
            format!("malformed structured record on line {}: {error}", index + 1)
        })?;
        if record_string(&record, "event") != Some(queue_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{queue_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let record = seen.ok_or_else(|| format!("the transcript has no `{queue_event}`"))?;
    require_control_header(
        &record,
        queue_event,
        &[
            "install_refusal",
            "queue_frames",
            "descriptor_address",
            "available_address",
            "used_address",
            "queue_enabled",
            "bus_master_granted",
            "bus_master_on",
        ],
    )?;

    let numbered = |field: &str| -> Result<u64, String> {
        record_u64(&record, field).ok_or_else(|| {
            format!("event `{queue_event}` has missing or invalid number field `{field}`")
        })
    };
    let boolean = |field: &str| -> Result<bool, String> {
        record_bool(&record, field).ok_or_else(|| format!("event `{queue_event}` has no `{field}`"))
    };

    let enabled = boolean("queue_enabled")?;
    let granted = boolean("bus_master_granted")?;
    let mastering = boolean("bus_master_on")?;
    let refusal = record_string(&record, "install_refusal")
        .ok_or_else(|| format!("event `{queue_event}` has no install_refusal"))?;

    // The ordering property the gate exists to hold. A device that is bus
    // mastering without a queue it has confirmed can write wherever its
    // registers happen to point, which is the one outcome none of the host
    // tests can rule out on real hardware.
    if mastering && !enabled {
        return Err(format!(
            "`{queue_event}` reports the device bus mastering with no queue it \
             confirmed; the grant must come after the queue, never before"
        ));
    }
    if granted && !enabled {
        return Err(format!(
            "`{queue_event}` granted bus mastering without an enabled queue"
        ));
    }
    if !refusal.is_empty() {
        return Err(format!(
            "`{queue_event}` refused to install a queue: {refusal}"
        ));
    }
    if !enabled {
        return Err(format!(
            "`{queue_event}` reports no enabled queue and gave no reason"
        ));
    }
    if !mastering {
        return Err(format!(
            "`{queue_event}` installed a queue but the device is not bus mastering, \
             so it cannot reach the queue it was given"
        ));
    }

    // The frames taken must be what that many bytes needs, no more.
    let frame_bytes = 4096;
    let frames = numbered("queue_frames")?;
    let expected_frames = queue_total.div_ceil(frame_bytes);
    if frames != expected_frames {
        return Err(format!(
            "`{queue_event}` took {frames} frames for {queue_total} bytes; \
             {expected_frames} is what that needs"
        ));
    }

    let descriptor = numbered("descriptor_address")?;
    let available = numbered("available_address")?;
    let used = numbered("used_address")?;
    // Zero is how a virtio device reports that a queue is absent, so an
    // address of zero would be indistinguishable from no queue at all.
    for (name, address) in [
        ("descriptor_address", descriptor),
        ("available_address", available),
        ("used_address", used),
    ] {
        if address == 0 {
            return Err(format!("`{queue_event}` gave the device {name} of zero"));
        }
    }
    // The base came from the frame allocator, so it is frame aligned, and that
    // is what makes every structure's own alignment hold.
    if descriptor % frame_bytes != 0 {
        return Err(format!(
            "`{queue_event}` placed the descriptor table at {descriptor:#x}, which is \
             not frame aligned and so did not come from the frame allocator"
        ));
    }
    // Recomputed from the specification, exactly as the total above was.
    let descriptors = queue_size * 16;
    let available_bytes = 6 + queue_size * 2;
    let used_offset = (descriptors + available_bytes + 3) & !3;
    if available != descriptor + descriptors {
        return Err(format!(
            "`{queue_event}` put the available ring at {available:#x}; the \
             specification puts it {descriptors} bytes after the descriptor table"
        ));
    }
    if used != descriptor + used_offset {
        return Err(format!(
            "`{queue_event}` put the used ring at {used:#x}; the specification puts \
             it {used_offset} bytes after the descriptor table"
        ));
    }
    // Every structure must lie inside the frames that were actually taken.
    let Some(end) = used.checked_add(6 + queue_size * 8) else {
        return Err(format!(
            "`{queue_event}` describes a queue that wraps the address space"
        ));
    };
    if end > descriptor + frames * frame_bytes {
        return Err(format!(
            "`{queue_event}` describes a queue reaching {end:#x}, past the \
             {frames} frames it took"
        ));
    }

    println!(
        "Queue installed: {frames} frames at {descriptor:#x}, available at \
         {available:#x}, used at {used:#x}"
    );
    println!(
        "Bus mastering granted by this kernel: {granted}; device is bus mastering: \
         {mastering}. The grant followed the queue."
    );
    verify_buffers(transcript, descriptor, frames * frame_bytes)
}

/// Check the record for the buffers offered to the device.
///
/// The device is bus mastering by the time this is written, so the addresses
/// here are memory it will be permitted to write into as soon as the driver
/// declares itself ready. The property that matters is where they are not: a
/// buffer overlapping the queue's own structures would have the device
/// writing packets over the descriptors that tell it where to write.
fn verify_buffers(transcript: &str, queue_base: u64, queue_bytes: u64) -> Result<(), String> {
    let mut seen = None;
    for (index, line) in transcript.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let record = json_parser::new(line).parse_record().map_err(|error| {
            format!("malformed structured record on line {}: {error}", index + 1)
        })?;
        if record_string(&record, "event") != Some(buffers_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{buffers_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let record = seen.ok_or_else(|| format!("the transcript has no `{buffers_event}`"))?;
    require_control_header(
        &record,
        buffers_event,
        &[
            "offer_refusal",
            "buffers_offered",
            "buffer_frames",
            "first_buffer_address",
            "buffer_length",
            "available_index",
            "driver_ok",
        ],
    )?;

    let numbered = |field: &str| -> Result<u64, String> {
        record_u64(&record, field).ok_or_else(|| {
            format!("event `{buffers_event}` has missing or invalid number field `{field}`")
        })
    };
    let refusal = record_string(&record, "offer_refusal")
        .ok_or_else(|| format!("event `{buffers_event}` has no offer_refusal"))?;
    if !refusal.is_empty() {
        return Err(format!(
            "`{buffers_event}` refused to offer buffers: {refusal}"
        ));
    }
    // The driver must not have declared itself ready: until it does, the
    // device is forbidden from looking at the queue, which is what makes the
    // claim that nothing has been written into these buffers checkable.
    if record_bool(&record, "driver_ok") != Some(false) {
        return Err(format!(
            "`{buffers_event}` reports the driver ready, which no step has yet declared"
        ));
    }

    let offered = numbered("buffers_offered")?;
    let buffer_frames = numbered("buffer_frames")?;
    let first = numbered("first_buffer_address")?;
    let length = numbered("buffer_length")?;
    let published = numbered("available_index")?;

    if offered == 0 {
        return Err(format!(
            "`{buffers_event}` offered no buffers and gave no reason"
        ));
    }
    // Every buffer the ring counts must be one that was described.
    if published != offered {
        return Err(format!(
            "`{buffers_event}` published {published} entries for {offered} descriptors; \
             the available index must count exactly what was written"
        ));
    }
    // One frame per buffer, which is what makes the extent below exact.
    let frame_bytes = 4096;
    if length != frame_bytes || buffer_frames != offered {
        return Err(format!(
            "`{buffers_event}` offered {offered} buffers of {length} bytes from \
             {buffer_frames} frames; one whole frame each is what the kernel claims"
        ));
    }
    if first == 0 || first % frame_bytes != 0 {
        return Err(format!(
            "`{buffers_event}` placed the first buffer at {first:#x}, which did not \
             come from the frame allocator"
        ));
    }

    // The buffers and the queue must not overlap. This is the one failure that
    // a device permitted to write could not be recovered from: packets landing
    // on the descriptor table that directs them.
    let Some(buffer_end) = first.checked_add(buffer_frames * frame_bytes) else {
        return Err(format!(
            "`{buffers_event}` describes buffers that wrap the address space"
        ));
    };
    let Some(queue_end) = queue_base.checked_add(queue_bytes) else {
        return Err(format!(
            "`{queue_event}` describes a queue that wraps the address space"
        ));
    };
    if first < queue_end && queue_base < buffer_end {
        return Err(format!(
            "`{buffers_event}` offers {first:#x}..{buffer_end:#x}, which overlaps the \
             queue at {queue_base:#x}..{queue_end:#x}: the device would write packets \
             over the descriptors that direct it"
        ));
    }

    println!(
        "Buffers offered: {offered} of {length} bytes at {first:#x}..{buffer_end:#x}, \
         clear of the queue at {queue_base:#x}..{queue_end:#x}"
    );
    println!("At this point the driver is not yet ready, so the device may not read any of it.");
    verify_ready(transcript, offered, first, buffer_end)
}

/// Check the record for the driver declaring itself ready.
///
/// After this the device is permitted to read the queue and write into the
/// buffers whenever it likes, so what is checked here is the handover itself:
/// that the device holds DRIVER_OK by its own account, that the doorbell this
/// kernel wrote was the one the device published, and that the state read
/// afterwards is consistent with a backend carrying no traffic.
fn verify_ready(
    transcript: &str,
    offered: u64,
    buffer_base: u64,
    buffer_end: u64,
) -> Result<(), String> {
    let mut seen = None;
    for (index, line) in transcript.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let record = json_parser::new(line).parse_record().map_err(|error| {
            format!("malformed structured record on line {}: {error}", index + 1)
        })?;
        if record_string(&record, "event") != Some(ready_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{ready_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let record = seen.ok_or_else(|| format!("the transcript has no `{ready_event}`"))?;
    require_control_header(
        &record,
        ready_event,
        &[
            "ready_refusal",
            "driver_ok",
            "status",
            "notify_offset",
            "notify_written_at",
            "queue_announced",
            "used_index",
            "first_buffer_clear",
            "status_after_notify",
            "device_rejected_queue",
        ],
    )?;

    let numbered = |field: &str| -> Result<u64, String> {
        record_u64(&record, field).ok_or_else(|| {
            format!("event `{ready_event}` has missing or invalid number field `{field}`")
        })
    };
    let boolean = |field: &str| -> Result<bool, String> {
        record_bool(&record, field).ok_or_else(|| format!("event `{ready_event}` has no `{field}`"))
    };
    let refusal = record_string(&record, "ready_refusal")
        .ok_or_else(|| format!("event `{ready_event}` has no ready_refusal"))?;
    if !refusal.is_empty() {
        return Err(format!(
            "`{ready_event}` refused to declare the driver ready: {refusal}"
        ));
    }

    // The status bits the specification fixes. The driver sets each in turn,
    // so a ready device holds all four and neither failure bit.
    let acknowledge = 1;
    let driver = 2;
    let driver_ok = 4;
    let features_ok = 8;
    let needs_reset = 64;
    let failed = 128;

    let status = numbered("status")?;
    if !boolean("driver_ok")? {
        return Err(format!(
            "`{ready_event}` reports the driver not ready and gave no reason"
        ));
    }
    let wanted = acknowledge | driver | driver_ok | features_ok;
    if status & wanted != wanted {
        return Err(format!(
            "`{ready_event}` reports status {status:#x}; a ready driver holds \
             acknowledge, driver, features_ok and driver_ok, which is {wanted:#x}"
        ));
    }
    if status & (needs_reset | failed) != 0 {
        return Err(format!(
            "`{ready_event}` reports status {status:#x}, in which the device has failed \
             or asked to be reset"
        ));
    }

    // The doorbell must be where the device said, not where this kernel would
    // prefer. The multiplier comes from the function record, so the product is
    // recomputed here from two values the device published.
    if !boolean("queue_announced")? {
        return Err(format!("`{ready_event}` did not announce the queue"));
    }
    let offset = numbered("notify_offset")?;
    let written_at = numbered("notify_written_at")?;
    let multiplier = multiplier_from(transcript)?;
    let expected = offset
        .checked_mul(multiplier)
        .ok_or_else(|| format!("`{ready_event}` has a notify offset that cannot be scaled"))?;
    if written_at != expected {
        return Err(format!(
            "`{ready_event}` wrote the doorbell at {written_at}; the device's offset \
             {offset} times its multiplier {multiplier} is {expected}"
        ));
    }

    // Nothing reaches this guest, so the device should have taken nothing and
    // written nothing. Both are the device's doing, not the kernel's, which is
    // why they are reported rather than asserted in the kernel.
    // The used index counts every completion the device has ever published,
    // not the buffers outstanding, so over several exchanges it passes the
    // number of buffers and that is not an error. What it must equal is the
    // number of exchanges, which is checked against the transmit record below,
    // where that count is.
    let used = numbered("used_index")?;
    // A reply is expected, because this kernel now transmits. What arrived is
    // checked in the transmit record, where the frame's own fields are; here
    // only the count is bounded. `first_buffer_clear` is no longer evidence of
    // anything either way: a received frame begins with the device's header,
    // which is twelve zero bytes, so a buffer holding a packet still reads as
    // cleared at its head. It is reported and not asserted on.
    let _ = (buffer_base, buffer_end);

    // A tripwire only. A clean status does not establish that the descriptors
    // are well formed: a deliberately malformed available index was measured
    // to leave the status at 0xf, because a device with no traffic never reads
    // the ring. So this refuses a rejection and claims nothing from its
    // absence.
    if boolean("device_rejected_queue")? {
        let after = numbered("status_after_notify")?;
        return Err(format!(
            "`{ready_event}` reports the device rejected the queue at status {after:#x}"
        ));
    }

    println!("Driver ready: status {status:#x}, queue announced at doorbell {written_at}.");
    verify_transmit(transcript, offered, buffer_base, buffer_end, used)
}

/// Check the record for the frame this kernel sent and the reply it drew.
///
/// This is the first step whose evidence is the device acting rather than
/// answering: a completion in the used ring can only have been written by a
/// device that read the descriptor table, the available ring and the buffer.
fn verify_transmit(
    transcript: &str,
    offered: u64,
    buffer_base: u64,
    buffer_end: u64,
    receive_used: u64,
) -> Result<(), String> {
    let mut seen = None;
    for (index, line) in transcript.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let record = json_parser::new(line).parse_record().map_err(|error| {
            format!("malformed structured record on line {}: {error}", index + 1)
        })?;
        if record_string(&record, "event") != Some(transmit_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{transmit_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let record = seen.ok_or_else(|| format!("the transcript has no `{transmit_event}`"))?;
    require_control_header(
        &record,
        transmit_event,
        &[
            "transmit_refusal",
            "mac_known",
            "mac",
            "transmit_queue_size",
            "transmit_queue_enabled",
            "transmit_descriptor_address",
            "transmit_used_address",
            "frame_address",
            "frame_length",
            "transmit_notify_offset",
            "transmit_notify_written_at",
            "transmit_used_index",
            "transmit_completed",
            "transmit_descriptor_returned",
            "transmit_bytes_written",
            "transmit_used_refusal",
            "transmit_polls",
            "receive_completed",
            "receive_descriptor",
            "receive_written",
            "receive_used_refusal",
            "receive_addressed_to_us",
            "receive_ethertype",
            "receive_arp_operation",
            "exchanges_wanted",
            "exchanges_completed",
            "replies_received",
            "buffers_in_use",
            "descriptors_reused",
        ],
    )?;

    let numbered = |field: &str| -> Result<u64, String> {
        record_u64(&record, field).ok_or_else(|| {
            format!("event `{transmit_event}` has missing or invalid number field `{field}`")
        })
    };
    let boolean = |field: &str| -> Result<bool, String> {
        record_bool(&record, field)
            .ok_or_else(|| format!("event `{transmit_event}` has no `{field}`"))
    };
    for (field, what) in [
        ("transmit_refusal", "send a frame"),
        ("transmit_used_refusal", "read what the device did with it"),
        ("receive_used_refusal", "read what arrived"),
    ] {
        let refusal = record_string(&record, field)
            .ok_or_else(|| format!("event `{transmit_event}` has no {field}"))?;
        if !refusal.is_empty() {
            return Err(format!("`{transmit_event}` refused to {what}: {refusal}"));
        }
    }

    // A frame whose source is not this interface is one a receiver may discard
    // and one this kernel has no business sending.
    if !boolean("mac_known")? {
        return Err(format!(
            "`{transmit_event}` sent a frame without knowing this interface's address"
        ));
    }
    let mac = record_string(&record, "mac")
        .ok_or_else(|| format!("event `{transmit_event}` has no mac"))?;
    if mac.len() != 17 || mac.split(':').count() != 6 {
        return Err(format!(
            "`{transmit_event}` reports `{mac}`, which is not six hex octets"
        ));
    }
    if mac == "00:00:00:00:00:00" || mac == "ff:ff:ff:ff:ff:ff" {
        return Err(format!(
            "`{transmit_event}` reports `{mac}`, which no interface has"
        ));
    }

    // The frame and the queue must be in different memory from each other and
    // from the receive queue's buffers, or the device would be reading a frame
    // out of a structure something else is using.
    if !boolean("transmit_queue_enabled")? {
        return Err(format!(
            "`{transmit_event}` did not enable the transmit queue"
        ));
    }
    let frame_at = numbered("frame_address")?;
    let frame_length = numbered("frame_length")?;
    // A minimal ARP request: twelve bytes of device header, fourteen of
    // Ethernet and twenty-eight of ARP.
    if frame_length != 54 {
        return Err(format!(
            "`{transmit_event}` told the device to read {frame_length} bytes; a header \
             and an ARP request is 54"
        ));
    }
    if frame_at % 4096 != 0 {
        return Err(format!(
            "`{transmit_event}` put the frame at {frame_at:#x}, which did not come from \
             the frame allocator"
        ));
    }
    let frame_end = frame_at + frame_length;
    if frame_at < buffer_end && buffer_base < frame_end {
        return Err(format!(
            "`{transmit_event}` put the frame at {frame_at:#x}..{frame_end:#x}, inside \
             the receive buffers at {buffer_base:#x}..{buffer_end:#x}"
        ));
    }

    // The completion. Nothing but a device that read the descriptor table and
    // the available ring could have written this.
    if !boolean("transmit_completed")? {
        return Err(format!(
            "`{transmit_event}` reports the device never finished with the frame"
        ));
    }
    // One completion per frame sent, counted by the device. This is checked
    // against the exchange count below, once that has been read.
    let used = numbered("transmit_used_index")?;
    if used == 0 {
        return Err(format!(
            "`{transmit_event}` reports the device never finished a frame"
        ));
    }
    // The transmit queue holds one descriptor per frame that can be in flight,
    // and the driver uses them in turn, so a completion must name one of
    // those and no other. It used to be descriptor 0 and only 0, which was
    // true while there was one frame buffer; it stopped being true the moment
    // a burst could have four of them outstanding, and this check failed
    // before anything else noticed -- which is the check doing its job.
    const frames_in_flight: u64 = 4;
    let returned = numbered("transmit_descriptor_returned")?;
    if returned >= frames_in_flight {
        return Err(format!(
            "`{transmit_event}` reports the device finished descriptor \
             {returned}; only {frames_in_flight} frames are offered, as \
             descriptors 0 to {}",
            frames_in_flight - 1
        ));
    }
    // A transmit buffer is read-only, so a device reporting bytes written into
    // it either wrote where it should not have or is miscounting.
    let written_into = numbered("transmit_bytes_written")?;
    if written_into != 0 {
        return Err(format!(
            "`{transmit_event}` reports the device wrote {written_into} bytes into a \
             buffer it was given read-only"
        ));
    }
    let polls = numbered("transmit_polls")?;
    if polls == 0 {
        return Err(format!(
            "`{transmit_event}` reports the used ring was never read"
        ));
    }

    // The reply. Transmitting gave the segment something to answer, so this is
    // traffic this kernel caused, and what came back is checked rather than
    // assumed to be the answer.
    if !boolean("receive_completed")? {
        return Err(format!(
            "`{transmit_event}` reports nothing arrived in answer to the frame"
        ));
    }
    let arrived = numbered("receive_written")?;
    if !(26..=4096).contains(&arrived) {
        return Err(format!(
            "`{transmit_event}` reports an arrival of {arrived} bytes, which is either \
             too short for a header and an Ethernet frame or longer than the buffer"
        ));
    }
    let descriptor = numbered("receive_descriptor")?;
    if descriptor >= offered {
        return Err(format!(
            "`{transmit_event}` reports the device filled descriptor {descriptor}; only \
             {offered} were offered"
        ));
    }
    if !boolean("receive_addressed_to_us")? {
        return Err(format!(
            "`{transmit_event}` reports an arrival addressed to another interface"
        ));
    }
    let ethertype = numbered("receive_ethertype")?;
    if ethertype != 0x0806 {
        return Err(format!(
            "`{transmit_event}` reports an arrival carrying {ethertype:#x}; the frame \
             sent was ARP, which is 0x806"
        ));
    }
    let operation = numbered("receive_arp_operation")?;
    if operation != 2 {
        return Err(format!(
            "`{transmit_event}` reports ARP operation {operation}; a reply is 2, and a \
             request would mean this kernel heard its own frame"
        ));
    }

    println!(
        "Frame sent: {frame_length} bytes from {mac} at {frame_at:#x}, which the device \
         finished with after {polls} read(s) of the used ring, writing nothing into it."
    );
    // The exchanges. This is where a queue that works once is told apart from
    // a queue that keeps working, so the shape of the test is checked before
    // its result: more exchanges than buffers, or the result proves nothing.
    let wanted = numbered("exchanges_wanted")?;
    let completed = numbered("exchanges_completed")?;
    let replies = numbered("replies_received")?;
    let in_use = numbered("buffers_in_use")?;
    let reused = numbered("descriptors_reused")?;

    if wanted <= offered {
        return Err(format!(
            "`{transmit_event}` ran {wanted} exchanges over {offered} buffers; with no \
             more exchanges than buffers, finishing them proves nothing about refilling"
        ));
    }
    if completed != wanted {
        return Err(format!(
            "`{transmit_event}` finished {completed} of {wanted} exchanges, so the \
             datapath stalled"
        ));
    }
    if replies != completed {
        return Err(format!(
            "`{transmit_event}` reports {replies} replies to {completed} exchanges"
        ));
    }
    // The device's own count of receive completions, from the other record,
    // against this kernel's count of exchanges. They are written by different
    // parties about the same events, so disagreement means one of them is
    // miscounting.
    if used != u64::from(completed as u32) {
        return Err(format!(
            "the device published {used} transmit completions but this kernel finished \
             {completed} exchanges"
        ));
    }
    if receive_used != completed {
        return Err(format!(
            "the device published {receive_used} receive completions but this kernel \
             finished {completed} exchanges"
        ));
    }
    if in_use != offered {
        return Err(format!(
            "`{transmit_event}` reports the device filled {in_use} of {offered} buffers; \
             over {wanted} exchanges it should have come round to all of them"
        ));
    }
    // Every exchange past the first pass through the buffers had to land in a
    // buffer that was given back, so this is the count refilling is worth.
    let expected_reuse = wanted - offered;
    if reused != expected_reuse {
        return Err(format!(
            "`{transmit_event}` reports {reused} buffers refilled and reused; \
             {wanted} exchanges over {offered} buffers needs {expected_reuse}"
        ));
    }

    println!(
        "Reply received: {arrived} bytes into descriptor {descriptor}, an ARP reply \
         addressed to this interface. The device read what this kernel wrote."
    );
    println!(
        "{completed} of {wanted} exchanges completed, all answered, over {offered} \
         buffers: {reused} of the replies landed in a buffer that had been used and \
         given back, which only a refilled queue can do."
    );
    verify_echo(transcript, mac)?;
    verify_address(transcript)?;
    verify_file(transcript)
}

/// Check the record for the file read from a server.
///
/// This is the only exchange in the probe where the server decides what
/// arrives. Everything else either sent bytes and looked for an answer, or
/// read a reply whose every field the kernel had written moments before. So
/// it is the only one whose checksums were computed by somebody else over
/// bytes the kernel had not seen, and the only one where the content can be
/// compared against something this verifier knows independently.
fn verify_file(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for (index, line) in transcript.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let record = json_parser::new(line).parse_record().map_err(|error| {
            format!("malformed structured record on line {}: {error}", index + 1)
        })?;
        if record_string(&record, "event") != Some(file_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{file_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let record = seen.ok_or_else(|| format!("the transcript has no `{file_event}`"))?;
    require_control_header(
        &record,
        file_event,
        &[
            "file_refusal",
            "file_asked",
            "file_complete",
            "file_bytes",
            "file_blocks",
            "file_sum",
            "file_port",
            "file_polls",
        ],
    )?;

    let boolean = |field: &str| -> Result<bool, String> {
        record_bool(&record, field).ok_or_else(|| format!("event `{file_event}` has no `{field}`"))
    };
    let number = |field: &str| -> Result<u64, String> {
        record_u64(&record, field).ok_or_else(|| format!("event `{file_event}` has no `{field}`"))
    };
    let refusal = record_string(&record, "file_refusal")
        .ok_or_else(|| format!("event `{file_event}` has no file_refusal"))?;
    if !refusal.is_empty() {
        return Err(format!(
            "`{file_event}` refused to read the file: {refusal}"
        ));
    }
    if !boolean("file_asked")? {
        return Err(format!("`{file_event}` never asked for the file"));
    }
    if !boolean("file_complete")? {
        return Err(format!(
            "`{file_event}` reports the transfer never finished, so the file is partial"
        ));
    }

    // What the backend was given to serve, which this verifier knows and the
    // kernel does not: the kernel asked for a name and reported what came
    // back.
    let expected = probe_file_bytes();
    let read = number("file_bytes")?;
    if read != expected.len() as u64 {
        return Err(format!(
            "`{file_event}` read {read} bytes, but the file served is {} long",
            expected.len()
        ));
    }
    // The sum is the part that establishes the bytes are the right ones. A
    // transfer that dropped, repeated or reordered a block would report the
    // right length and a different sum.
    let sum = number("file_sum")?;
    let want = u64::from(internet_sum(&expected));
    if sum != want {
        return Err(format!(
            "`{file_event}` reports a sum of {sum} over what it read, but the file served \
             sums to {want}: the bytes that arrived are not the bytes that were sent"
        ));
    }
    // Three blocks for 1500 bytes: two full and one short, the short one being
    // what ends a transfer.
    let blocks = number("file_blocks")?;
    let wanted_blocks = expected.len().div_ceil(512) as u64;
    if blocks != wanted_blocks {
        return Err(format!(
            "`{file_event}` reports {blocks} blocks for {} bytes, which needs {wanted_blocks}",
            expected.len()
        ));
    }

    // The port the transfer ran on, which the kernel reads from the first
    // block rather than assuming.
    //
    // This check used to refuse port 69, on the reasoning that a server
    // answers a transfer from a fresh port and so a kernel reporting the
    // request port must have assumed it. **That was measured and it is
    // wrong.** This backend answers from port 69 itself, so the assertion
    // failed against a working transfer -- and worse, it was never evidence
    // of what it claimed: it asserts a property of the server, not of the
    // kernel. A kernel that hardcoded 69 would pass it here too.
    //
    // So what is checked is what can be: that a port was read from a datagram
    // at all. That the kernel *learns* it rather than assuming it is
    // established by its own test over a server that does use a fresh port,
    // and this run cannot distinguish the two. The limitation is recorded
    // rather than papered over with an assertion that looks stronger than it
    // is.
    let port = number("file_port")?;
    if port == 0 {
        return Err(format!(
            "`{file_event}` reports no port for the transfer, so none was read from a block"
        ));
    }
    if number("file_polls")? == 0 {
        return Err(format!("`{file_event}` reports no blocks were waited for"));
    }

    println!(
        "Read {read} bytes of `{probe_file_name}` from the server in {blocks} blocks, \
         acknowledged on port {port}. The bytes sum to {sum}, the same as the file the \
         backend was given: every block's checksum was computed by the server over bytes \
         this kernel had not seen."
    );
    Ok(())
}

/// Check the record for the address a server offered.
///
/// This is the first datagram the kernel sent, and so the first test of UDP's
/// checksum against something that did not compute it. That checksum covers a
/// pseudo-header which is never transmitted -- the addresses, the protocol and
/// the length -- so a server that answers at all has rebuilt the same
/// pseudo-header and got the same sum. The kernel's own tests cannot establish
/// that, because they check one implementation against itself.
fn verify_address(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for (index, line) in transcript.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let record = json_parser::new(line).parse_record().map_err(|error| {
            format!("malformed structured record on line {}: {error}", index + 1)
        })?;
        if record_string(&record, "event") != Some(address_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{address_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let record = seen.ok_or_else(|| format!("the transcript has no `{address_event}`"))?;
    require_control_header(
        &record,
        address_event,
        &[
            "address_refusal",
            "address_asked",
            "address_offered",
            "address",
            "address_transaction",
            "address_polls",
            "address_server",
            "address_server_named",
            "address_claimed",
            "address_acknowledged",
            "echo_from_granted",
        ],
    )?;

    let boolean = |field: &str| -> Result<bool, String> {
        record_bool(&record, field)
            .ok_or_else(|| format!("event `{address_event}` has no `{field}`"))
    };
    let refusal = record_string(&record, "address_refusal")
        .ok_or_else(|| format!("event `{address_event}` has no address_refusal"))?;
    if !refusal.is_empty() {
        return Err(format!(
            "`{address_event}` refused to obtain an address: {refusal}"
        ));
    }
    if !boolean("address_asked")? {
        return Err(format!("`{address_event}` never asked for an address"));
    }
    if !boolean("address_offered")? {
        return Err(format!(
            "`{address_event}` reports no server offered an address"
        ));
    }

    // The offered address, checked for being an address rather than for being
    // any particular one: what a backend hands out is its business, and
    // pinning it here would put a constant back in exactly the place this
    // exchange exists to remove one from.
    let offered = record_string(&record, "address")
        .ok_or_else(|| format!("event `{address_event}` has no address"))?;
    let parts: Vec<&str> = offered.split('.').collect();
    if parts.len() != 4 {
        return Err(format!(
            "`{address_event}` reports `{offered}`, which is not four decimal octets"
        ));
    }
    let mut octets = [0u16; 4];
    for (slot, part) in octets.iter_mut().zip(&parts) {
        *slot = part
            .parse()
            .map_err(|_| format!("`{address_event}` reports `{offered}`, which is not numeric"))?;
        if *slot > 255 {
            return Err(format!(
                "`{address_event}` reports `{offered}`, which has an octet above 255"
            ));
        }
    }
    // The addresses a host may not be given: nowhere, everywhere, and the
    // loopback range, none of which a server should offer and none of which
    // would work on a segment.
    if octets == [0, 0, 0, 0] {
        return Err(format!(
            "`{address_event}` reports an offer of {offered}, which is no address"
        ));
    }
    if octets == [255, 255, 255, 255] {
        return Err(format!(
            "`{address_event}` reports an offer of {offered}, which is everyone"
        ));
    }
    if octets[0] == 127 {
        return Err(format!(
            "`{address_event}` reports an offer of {offered}, which never leaves the host"
        ));
    }
    if record_u64(&record, "address_polls") == Some(0) {
        return Err(format!(
            "`{address_event}` reports the offer was never waited for"
        ));
    }

    // An offer is a reservation. Until it is claimed and the claim granted,
    // the server may give the address to somebody else, so a run that stopped
    // at the offer has not obtained an address -- it has been promised one.
    if !boolean("address_claimed")? {
        return Err(format!(
            "`{address_event}` never claimed the offer, so the address is only reserved"
        ));
    }
    if !boolean("address_acknowledged")? {
        return Err(format!(
            "`{address_event}` reports the claim was never acknowledged"
        ));
    }
    // A claim has to name the server whose offer it accepts, so that any other
    // server which offered knows it was declined.
    if !boolean("address_server_named")? {
        return Err(format!(
            "`{address_event}` reports the server never named itself, so the claim could \
             not say whose offer it accepted"
        ));
    }
    let server = record_string(&record, "address_server")
        .ok_or_else(|| format!("event `{address_event}` has no address_server"))?;
    if server == "0.0.0.0" || server == "255.255.255.255" {
        return Err(format!(
            "`{address_event}` reports a server at {server}, which is no server"
        ));
    }
    if server == offered {
        return Err(format!(
            "`{address_event}` reports the server at {server}, which is the address it \
             offered, so one of the two was read from the wrong field"
        ));
    }
    // And the address has to be used, or obtaining it was decorative -- the
    // same objection that had the gateway's hardware address learned.
    if !boolean("echo_from_granted")? {
        return Err(format!(
            "`{address_event}` reports the echo was not sent from the granted address, \
             so obtaining one changed nothing"
        ));
    }

    println!(
        "Address obtained from the server at {server}: offered {offered}, claimed, and \
         granted. A server that answered checked the datagram's sum over a pseudo-header \
         it rebuilt itself."
    );
    println!(
        "The echo above was sent from {offered}, which this kernel was granted rather than told."
    );
    Ok(())
}

/// Check the record for the echo request and the answer to it.
///
/// This is the first exchange that is not about the segment. A host that
/// answers an echo request has read an IPv4 header, checked two separate sums
/// and routed a reply back, so an answer that matches what was asked is
/// evidence of rather more than a working queue.
fn verify_echo(transcript: &str, mac: &str) -> Result<(), String> {
    let mut seen = None;
    for (index, line) in transcript.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let record = json_parser::new(line).parse_record().map_err(|error| {
            format!("malformed structured record on line {}: {error}", index + 1)
        })?;
        if record_string(&record, "event") != Some(echo_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{echo_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let record = seen.ok_or_else(|| format!("the transcript has no `{echo_event}`"))?;
    require_control_header(
        &record,
        echo_event,
        &[
            "echo_refusal",
            "gateway_known",
            "gateway",
            "echo_sent",
            "echo_answered",
            "echo_identifier",
            "echo_sequence",
            "echo_payload_intact",
            "echo_bytes_returned",
            "echo_polls",
        ],
    )?;

    let numbered = |field: &str| -> Result<u64, String> {
        record_u64(&record, field).ok_or_else(|| {
            format!("event `{echo_event}` has missing or invalid number field `{field}`")
        })
    };
    let boolean = |field: &str| -> Result<bool, String> {
        record_bool(&record, field).ok_or_else(|| format!("event `{echo_event}` has no `{field}`"))
    };
    let refusal = record_string(&record, "echo_refusal")
        .ok_or_else(|| format!("event `{echo_event}` has no echo_refusal"))?;
    if !refusal.is_empty() {
        return Err(format!(
            "`{echo_event}` refused to exchange an echo: {refusal}"
        ));
    }

    // The gateway's address must have been learned, and must not be this
    // interface's own: a packet addressed to ourselves never leaves, and would
    // make the whole exchange a loopback dressed as a round trip.
    if !boolean("gateway_known")? {
        return Err(format!(
            "`{echo_event}` reports the gateway's address was never learned"
        ));
    }
    let gateway = record_string(&record, "gateway")
        .ok_or_else(|| format!("event `{echo_event}` has no gateway"))?;
    if gateway.len() != 17 || gateway.split(':').count() != 6 {
        return Err(format!(
            "`{echo_event}` reports a gateway of `{gateway}`, which is not six hex octets"
        ));
    }
    if gateway == "00:00:00:00:00:00" || gateway == "ff:ff:ff:ff:ff:ff" {
        return Err(format!(
            "`{echo_event}` reports a gateway of `{gateway}`, which no host has"
        ));
    }
    if gateway == mac {
        return Err(format!(
            "`{echo_event}` reports the gateway at `{gateway}`, which is this interface's \
             own address, so nothing left the machine"
        ));
    }

    if !boolean("echo_sent")? {
        return Err(format!("`{echo_event}` never sent the request"));
    }
    if !boolean("echo_answered")? {
        return Err(format!(
            "`{echo_event}` reports the request was never answered"
        ));
    }
    // The answer has to answer *this* question. A reply carrying someone
    // else's identifier is a reply and not an answer.
    let identifier = numbered("echo_identifier")?;
    let sequence = numbered("echo_sequence")?;
    if identifier != 0x4558 {
        return Err(format!(
            "`{echo_event}` reports an answer to identifier {identifier:#x}; this kernel \
             asked as 0x4558"
        ));
    }
    if sequence != 1 {
        return Err(format!(
            "`{echo_event}` reports an answer to sequence {sequence}; this kernel asked 1"
        ));
    }
    // Echo means the payload comes back unchanged. A reply with the right
    // headers and a mangled payload is the one failure that would otherwise
    // read as success.
    if !boolean("echo_payload_intact")? {
        return Err(format!(
            "`{echo_event}` reports the payload did not come back unchanged, so the \
             host replied without echoing"
        ));
    }
    // Twelve bytes of device header, fourteen of Ethernet, twenty of IPv4,
    // eight of ICMP and sixteen of payload.
    let returned = numbered("echo_bytes_returned")?;
    if returned != 70 {
        return Err(format!(
            "`{echo_event}` reports {returned} bytes back; a header, a frame and a \
             forty-four byte packet is 70"
        ));
    }
    let polls = numbered("echo_polls")?;
    if polls == 0 {
        return Err(format!(
            "`{echo_event}` reports the reply was never waited for"
        ));
    }

    println!(
        "Echo answered by {gateway}, learned by asking: identifier {identifier:#x}, \
         sequence {sequence}, {returned} bytes back after {polls} read(s), payload \
         unchanged. The gateway parsed an IPv4 header this kernel wrote and checked \
         both its sums."
    );
    Ok(())
}

/// The notify multiplier the device published, from the function record.
fn multiplier_from(transcript: &str) -> Result<u64, String> {
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if record_string(&record, "event") == Some(probe_event) {
            return record_u64(&record, "notify_multiplier")
                .ok_or_else(|| format!("`{probe_event}` has no notify_multiplier"));
        }
    }
    Err(format!("the transcript has no `{probe_event}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two records a passing run produces, taken from a real QEMU boot.
    /// The numbers are a real device's, but no assertion depends on them:
    /// every one is recomputed from the queue size, which is the point of the
    /// mutations below.
    fn valid_function() -> String {
        concat!(
            r#"{"schema":1,"event":"kernel.virtio_network_probe.function","level":"info","#,
            r#""found":true,"refusal":"","refused_structure":"","address":2147487744,"#,
            r#""common_base":4261412864,"common_length":4096,"notify_base":4261425152,"#,
            r#""notify_length":4096,"notify_multiplier":4,"decode_enabled_here":false,"#,
            r#""handshake_refusal":"","agreed_features":4294967328,"status":11,"#,
            r#""bus_master_on":true,"queue_size":256,"queue_total_length":6670}"#
        )
        .to_string()
    }

    fn valid_queue() -> String {
        concat!(
            r#"{"schema":1,"event":"kernel.virtio_network_probe.queue","level":"info","#,
            r#""install_refusal":"","queue_frames":2,"descriptor_address":1585152,"#,
            r#""available_address":1589248,"used_address":1589768,"queue_enabled":true,"#,
            r#""bus_master_granted":true,"bus_master_on":true}"#
        )
        .to_string()
    }

    fn valid_buffers() -> String {
        concat!(
            r#"{"schema":1,"event":"kernel.virtio_network_probe.buffers","level":"info","#,
            r#""offer_refusal":"","buffers_offered":4,"buffer_frames":4,"#,
            r#""first_buffer_address":1593344,"buffer_length":4096,"available_index":4,"#,
            r#""driver_ok":false}"#
        )
        .to_string()
    }

    fn valid_ready() -> String {
        concat!(
            r#"{"schema":1,"event":"kernel.virtio_network_probe.ready","level":"info","#,
            r#""ready_refusal":"","driver_ok":true,"status":15,"notify_offset":0,"#,
            r#""notify_written_at":0,"queue_announced":true,"used_index":8,"#,
            r#""first_buffer_clear":true,"status_after_notify":15,"#,
            r#""device_rejected_queue":false}"#
        )
        .to_string()
    }

    fn valid_transcript_without_file() -> String {
        format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{}",
            valid_function(),
            valid_queue(),
            valid_buffers(),
            valid_ready(),
            valid_transmit(),
            valid_echo(),
            valid_address()
        )
    }

    fn valid_transcript() -> String {
        format!("{}\n{}", valid_transcript_without_file(), valid_file())
    }

    fn valid_file() -> String {
        let bytes = probe_file_bytes();
        format!(
            concat!(
                r#"{{"schema":1,"event":"kernel.virtio_network_probe.file","level":"info","#,
                r#""file_refusal":"","file_asked":true,"file_complete":true,"#,
                r#""file_bytes":{},"file_blocks":{},"file_sum":{},"file_port":69,"file_polls":7}}"#
            ),
            bytes.len(),
            bytes.len().div_ceil(512),
            internet_sum(&bytes)
        )
    }

    /// Replace a field's value in the file record.
    fn file_with(field: &str, value: &str) -> String {
        let mut record = valid_file();
        let at = record
            .find(&format!("\"{field}\":"))
            .unwrap_or_else(|| panic!("the valid record has no {field}"));
        let start = at + field.len() + 3;
        let end = record[start..]
            .find([',', '}'])
            .map(|offset| start + offset)
            .unwrap();
        record = format!("{}{value}{}", &record[..start], &record[end..]);
        format!("{}\n{record}", valid_transcript_without_file())
    }

    fn valid_address() -> String {
        concat!(
            r#"{"schema":1,"event":"kernel.virtio_network_probe.address","level":"info","#,
            r#""address_refusal":"","address_asked":true,"address_offered":true,"#,
            r#""address":"10.0.2.15","address_transaction":1163395073,"address_polls":127,"#,
            r#""address_server":"10.0.2.2","address_server_named":true,"#,
            r#""address_claimed":true,"address_acknowledged":true,"echo_from_granted":true}"#
        )
        .to_string()
    }

    /// Replace a field's value in the address record.
    fn address_with(field: &str, value: &str) -> String {
        let mut record = valid_address();
        let at = record
            .find(&format!("\"{field}\":"))
            .unwrap_or_else(|| panic!("the valid record has no {field}"));
        let start = at + field.len() + 3;
        let end = record[start..]
            .find([',', '}'])
            .map(|offset| start + offset)
            .unwrap();
        record = format!("{}{value}{}", &record[..start], &record[end..]);
        format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{record}\n{}",
            valid_function(),
            valid_queue(),
            valid_buffers(),
            valid_ready(),
            valid_transmit(),
            valid_echo(),
            valid_file()
        )
    }

    fn valid_echo() -> String {
        concat!(
            r#"{"schema":1,"event":"kernel.virtio_network_probe.echo","level":"info","#,
            r#""echo_refusal":"","gateway_known":true,"gateway":"52:55:0a:00:02:02","#,
            r#""echo_sent":true,"echo_answered":true,"echo_identifier":17752,"#,
            r#""echo_sequence":1,"echo_payload_intact":true,"echo_bytes_returned":70,"#,
            r#""echo_polls":1}"#
        )
        .to_string()
    }

    /// Replace a field's value in the echo record.
    fn echo_with(field: &str, value: &str) -> String {
        let mut record = valid_echo();
        let at = record
            .find(&format!("\"{field}\":"))
            .unwrap_or_else(|| panic!("the valid record has no {field}"));
        let start = at + field.len() + 3;
        let end = record[start..]
            .find([',', '}'])
            .map(|offset| start + offset)
            .unwrap();
        record = format!("{}{value}{}", &record[..start], &record[end..]);
        format!(
            "{}\n{}\n{}\n{}\n{}\n{record}\n{}\n{}",
            valid_function(),
            valid_queue(),
            valid_buffers(),
            valid_ready(),
            valid_transmit(),
            valid_address(),
            valid_file()
        )
    }

    fn valid_transmit() -> String {
        concat!(
            r#"{"schema":1,"event":"kernel.virtio_network_probe.transmit","level":"info","#,
            r#""transmit_refusal":"","mac_known":true,"mac":"52:54:00:12:34:56","#,
            r#""transmit_queue_size":256,"transmit_queue_enabled":true,"#,
            r#""transmit_descriptor_address":1617920,"transmit_used_address":1622536,"#,
            r#""frame_address":1626112,"frame_length":54,"transmit_notify_offset":1,"#,
            r#""transmit_notify_written_at":4,"transmit_completed":true,"#,
            r#""transmit_descriptor_returned":0,"#,
            r#""transmit_bytes_written":0,"transmit_used_refusal":"","transmit_used_index":8,"#,
            r#""transmit_polls":394,"#,
            r#""receive_completed":true,"receive_descriptor":0,"receive_written":76,"#,
            r#""receive_used_refusal":"","receive_addressed_to_us":true,"#,
            r#""receive_ethertype":2054,"receive_arp_operation":2,"exchanges_wanted":8,"#,
            r#""exchanges_completed":8,"replies_received":8,"buffers_in_use":4,"#,
            r#""descriptors_reused":4}"#
        )
        .to_string()
    }

    fn transmit_with(field: &str, value: &str) -> String {
        transmit_fields(&[(field, value)])
    }

    /// Replace fields' values in the transmit record.
    fn transmit_fields(changes: &[(&str, &str)]) -> String {
        let mut record = valid_transmit();
        for (field, value) in changes {
            let at = record
                .find(&format!("\"{field}\":"))
                .unwrap_or_else(|| panic!("the valid record has no {field}"));
            let start = at + field.len() + 3;
            let end = record[start..]
                .find([',', '}'])
                .map(|offset| start + offset)
                .unwrap();
            record = format!("{}{value}{}", &record[..start], &record[end..]);
        }
        format!(
            "{}\n{}\n{}\n{}\n{record}\n{}\n{}\n{}",
            valid_function(),
            valid_queue(),
            valid_buffers(),
            valid_ready(),
            valid_echo(),
            valid_address(),
            valid_file()
        )
    }

    /// Replace a field's value in the readiness record.
    fn ready_with(field: &str, value: &str) -> String {
        let mut record = valid_ready();
        let at = record
            .find(&format!("\"{field}\":"))
            .unwrap_or_else(|| panic!("the valid record has no {field}"));
        let start = at + field.len() + 3;
        let end = record[start..]
            .find([',', '}'])
            .map(|offset| start + offset)
            .unwrap();
        record = format!("{}{value}{}", &record[..start], &record[end..]);
        format!(
            "{}\n{}\n{}\n{record}\n{}\n{}\n{}\n{}",
            valid_function(),
            valid_queue(),
            valid_buffers(),
            valid_transmit(),
            valid_echo(),
            valid_address(),
            valid_file()
        )
    }

    /// Replace fields' values in the buffers record.
    fn buffers_fields(changes: &[(&str, &str)]) -> String {
        let mut record = valid_buffers();
        for (field, value) in changes {
            let at = record
                .find(&format!("\"{field}\":"))
                .unwrap_or_else(|| panic!("the valid record has no {field}"));
            let start = at + field.len() + 3;
            let end = record[start..]
                .find([',', '}'])
                .map(|offset| start + offset)
                .unwrap();
            record = format!("{}{value}{}", &record[..start], &record[end..]);
        }
        format!(
            "{}\n{}\n{record}\n{}\n{}\n{}\n{}\n{}",
            valid_function(),
            valid_queue(),
            valid_ready(),
            valid_transmit(),
            valid_echo(),
            valid_address(),
            valid_file()
        )
    }

    fn buffers_with(field: &str, value: &str) -> String {
        buffers_fields(&[(field, value)])
    }

    /// Replace fields' values in the queue record.
    fn queue_fields(changes: &[(&str, &str)]) -> String {
        let mut record = valid_queue();
        for (field, value) in changes {
            let at = record
                .find(&format!("\"{field}\":"))
                .unwrap_or_else(|| panic!("the valid record has no {field}"));
            let start = at + field.len() + 3;
            let end = record[start..]
                .find([',', '}'])
                .map(|offset| start + offset)
                .unwrap();
            record = format!("{}{value}{}", &record[..start], &record[end..]);
        }
        format!("{}\n{record}", valid_function())
    }

    fn queue_with(field: &str, value: &str) -> String {
        queue_fields(&[(field, value)])
    }

    /// Assert the transcript is rejected, and rejected for the stated reason
    /// rather than for some other fault the mutation happened to introduce.
    fn rejected_because(transcript: &str, expected: &str) {
        match verify_transcript(transcript) {
            Ok(()) => panic!("accepted a transcript it should refuse: expected {expected}"),
            Err(reason) => assert!(
                reason.contains(expected),
                "refused for the wrong reason: wanted {expected}, got {reason}"
            ),
        }
    }

    #[test]
    fn accepts_a_real_passing_run_and_portable_line_endings() {
        verify_transcript(&valid_transcript()).unwrap();
        let windows = valid_transcript().replace('\n', "\r\n");
        verify_transcript(&format!("\r\n{windows}\r\n")).unwrap();
    }

    #[test]
    fn rejects_a_frame_the_device_never_finished_with() {
        // The completion is the whole evidence that the device read anything
        // this kernel wrote, so each way of not having one is refused.
        rejected_because(
            &transmit_with("transmit_completed", "false"),
            "never finished with the frame",
        );
        rejected_because(
            &transmit_with("transmit_used_index", "0"),
            "never finished a frame",
        );
        // The device's count of transmit completions against this kernel's
        // count of exchanges: one frame goes out per exchange.
        rejected_because(
            &transmit_with("transmit_used_index", "7"),
            "published 7 transmit completions but this kernel finished 8 exchanges",
        );
        rejected_because(
            &transmit_with("transmit_descriptor_returned", "4"),
            "finished descriptor 4",
        );
        rejected_because(
            &transmit_with("transmit_polls", "0"),
            "used ring was never read",
        );
    }

    #[test]
    fn rejects_a_device_that_wrote_into_a_buffer_given_read_only() {
        // A transmit descriptor carries no write flag, so any byte the device
        // reports writing into it is either a write it should not have made or
        // a count that cannot be trusted. Both are worth stopping on.
        rejected_because(
            &transmit_with("transmit_bytes_written", "1"),
            "into a buffer it was given read-only",
        );
        rejected_because(
            &transmit_with("transmit_bytes_written", "76"),
            "into a buffer it was given read-only",
        );
    }

    #[test]
    fn rejects_a_frame_sent_from_an_address_no_interface_has() {
        rejected_because(
            &transmit_with("mac_known", "false"),
            "without knowing this interface's address",
        );
        rejected_because(
            &transmit_with("mac", "\"00:00:00:00:00:00\""),
            "which no interface has",
        );
        rejected_because(
            &transmit_with("mac", "\"ff:ff:ff:ff:ff:ff\""),
            "which no interface has",
        );
        rejected_because(&transmit_with("mac", "\"52:54:00\""), "six hex octets");
        rejected_because(
            &transmit_with("transmit_refusal", "\"mac_unknown\""),
            "refused to send a frame: mac_unknown",
        );
    }

    #[test]
    fn rejects_a_frame_placed_where_something_else_is_already_working() {
        // The receive buffers in the valid records run 0x186000..0x18a000, so
        // a frame inside them would have the device reading what it is also
        // being asked to fill.
        rejected_because(
            &transmit_with("frame_address", "1597440"),
            "inside the receive buffers",
        );
        rejected_because(
            &transmit_with("frame_address", "1593345"),
            "did not come from the frame allocator",
        );
        // And the length must be the frame's, not the buffer's: a device told
        // to read more would transmit whatever followed.
        rejected_because(
            &transmit_with("frame_length", "4096"),
            "a header \
             and an ARP request is 54",
        );
        rejected_because(
            &transmit_with("transmit_queue_enabled", "false"),
            "did not enable the transmit queue",
        );
    }

    #[test]
    fn rejects_an_arrival_that_is_not_the_answer_to_what_was_sent() {
        rejected_because(
            &transmit_with("receive_completed", "false"),
            "nothing arrived in answer",
        );
        // Operation 1 is a request: hearing one back would mean the device
        // looped this kernel's own frame into its receive queue.
        rejected_because(&transmit_with("receive_arp_operation", "1"), "a reply is 2");
        rejected_because(
            &transmit_with("receive_ethertype", "2048"),
            "which is 0x806",
        );
        rejected_because(
            &transmit_with("receive_addressed_to_us", "false"),
            "addressed to another interface",
        );
        // Too short to hold a header and an Ethernet frame, or longer than the
        // buffer the device was given.
        rejected_because(&transmit_with("receive_written", "25"), "too short");
        rejected_because(
            &transmit_with("receive_written", "4097"),
            "longer than the buffer",
        );
        rejected_because(
            &transmit_with("receive_descriptor", "4"),
            "only 4 were offered",
        );
        rejected_because(
            &transmit_with("receive_used_refusal", "\"length_too_long\""),
            "refused to read what arrived: length_too_long",
        );
    }

    #[test]
    fn rejects_a_transfer_that_did_not_finish_or_never_started() {
        rejected_because(
            &file_with("file_asked", "false"),
            "never asked for the file",
        );
        rejected_because(
            &file_with("file_complete", "false"),
            "never finished, so the file is partial",
        );
        rejected_because(
            &file_with("file_refusal", "\"never_finished\""),
            "refused to read the file: never_finished",
        );
        rejected_because(&file_with("file_polls", "0"), "no blocks were waited for");
        // A port of zero means nothing was read out of a block, since the
        // field is only ever set from one that arrived.
        rejected_because(
            &file_with("file_port", "0"),
            "no port for the transfer, so none was read",
        );
    }

    #[test]
    fn rejects_a_file_whose_bytes_are_not_the_bytes_that_were_sent() {
        // The length alone would pass a transfer that dropped one block and
        // repeated another, so the sum is what establishes the content. This
        // verifier computes it from the file it served, with its own
        // implementation of the arithmetic: agreement means the file arrived,
        // not that one function agrees with itself.
        rejected_because(
            &file_with("file_sum", "1"),
            "the bytes that arrived are not the bytes that were sent",
        );
        rejected_because(
            &file_with("file_bytes", "1499"),
            "but the file served is 1500 long",
        );
        // 1500 bytes is three blocks: two full and one short. A count that
        // does not divide that way means blocks were lost or duplicated even
        // if the bytes happen to add up.
        rejected_because(&file_with("file_blocks", "2"), "which needs 3");
        rejected_because(&file_with("file_blocks", "4"), "which needs 3");
    }

    #[test]
    fn rejects_a_run_whose_file_record_never_arrived_or_arrived_twice() {
        assert!(verify_transcript(&valid_transcript_without_file()).is_err());
        let doubled = format!("{}\n{}", valid_transcript(), valid_file());
        assert!(verify_transcript(&doubled).is_err());
    }

    #[test]
    fn the_file_served_is_three_blocks_and_not_a_whole_number_of_them() {
        // A property of the fixture rather than of the kernel, asserted so a
        // later change to the file cannot quietly stop exercising a partial
        // block. A file that divided evenly would end with an empty block and
        // never test a short one.
        let bytes = probe_file_bytes();
        assert_eq!(bytes.len(), 1500);
        assert_ne!(bytes.len() % 512, 0);
        assert_eq!(bytes.len().div_ceil(512), 3);
        // And the sum is over content that is not uniform: a transfer that
        // repeated a block would otherwise produce a plausible sum.
        assert_ne!(internet_sum(&bytes), internet_sum(&bytes[..1000]));
    }

    #[test]
    fn rejects_a_run_that_never_obtained_an_address() {
        rejected_because(&address_with("address_asked", "false"), "never asked");
        rejected_because(
            &address_with("address_offered", "false"),
            "no server offered an address",
        );
        // What a server that discarded the datagram looks like. The pseudo-
        // header is only checked by the server, so this is what a wrong one
        // produces: silence.
        rejected_because(
            &address_with("address_refusal", "\"never_offered\""),
            "refused to obtain an address: never_offered",
        );
        rejected_because(&address_with("address_polls", "0"), "never waited for");
    }

    #[test]
    fn rejects_a_run_that_stopped_at_the_offer() {
        // An offer is a reservation: until it is claimed and granted, the
        // server may give the address to somebody else. A run that stopped
        // there has been promised an address, not given one.
        rejected_because(
            &address_with("address_claimed", "false"),
            "never claimed the offer, so the address is only reserved",
        );
        rejected_because(
            &address_with("address_acknowledged", "false"),
            "claim was never acknowledged",
        );
        rejected_because(
            &address_with("address_refusal", "\"never_acknowledged\""),
            "never_acknowledged",
        );
        // A claim must name whose offer it accepts, so other servers that
        // offered know they were declined.
        rejected_because(
            &address_with("address_server_named", "false"),
            "never named itself",
        );
        rejected_because(
            &address_with("address_server", "\"0.0.0.0\""),
            "which is no server",
        );
        // The server and the address it offered are different fields; reading
        // one from the other's place would make them equal.
        rejected_because(
            &address_with("address_server", "\"10.0.2.15\""),
            "one of the two was read from the wrong field",
        );
    }

    #[test]
    fn rejects_an_address_that_was_obtained_and_then_ignored() {
        // The objection that had the gateway's hardware address learned rather
        // than assumed, applied to this: an address obtained and not used
        // leaves the exchange decorative.
        rejected_because(
            &address_with("echo_from_granted", "false"),
            "not sent from the granted address, so obtaining one changed nothing",
        );
    }

    #[test]
    fn rejects_an_offer_that_is_not_a_usable_address() {
        rejected_because(
            &address_with("address", "\"0.0.0.0\""),
            "which is no address",
        );
        rejected_because(
            &address_with("address", "\"255.255.255.255\""),
            "which is everyone",
        );
        // Loopback would never leave the host, which would make the whole
        // exchange look like it worked while reaching nothing.
        rejected_because(
            &address_with("address", "\"127.0.0.1\""),
            "never leaves the host",
        );
        rejected_because(
            &address_with("address", "\"10.0.2\""),
            "four decimal octets",
        );
        rejected_because(
            &address_with("address", "\"10.0.2.300\""),
            "octet above 255",
        );
        rejected_because(&address_with("address", "\"10.0.2.x\""), "not numeric");
        // Any ordinary address is accepted: what a backend hands out is its
        // business, and pinning one here would put a constant back in the
        // place this exchange exists to remove one from.
        verify_transcript(&address_with("address", "\"192.168.7.42\"")).unwrap();
    }

    #[test]
    fn rejects_a_run_whose_address_record_never_arrived_or_arrived_twice() {
        let without = format!(
            "{}\n{}\n{}\n{}\n{}\n{}",
            valid_function(),
            valid_queue(),
            valid_buffers(),
            valid_ready(),
            valid_transmit(),
            valid_echo()
        );
        assert!(verify_transcript(&without).is_err());
        let doubled = format!("{}\n{}", valid_transcript(), valid_address());
        assert!(verify_transcript(&doubled).is_err());
    }

    #[test]
    fn rejects_an_echo_that_was_never_sent_or_never_answered() {
        rejected_because(&echo_with("echo_sent", "false"), "never sent the request");
        rejected_because(&echo_with("echo_answered", "false"), "never answered");
        // What a host that discarded the packet looks like: it checks the sums
        // and says nothing, which is the quietest failure in the stack.
        rejected_because(
            &echo_with("echo_refusal", "\"never_answered\""),
            "refused to exchange an echo: never_answered",
        );
        rejected_because(
            &echo_with("echo_refusal", "\"gateway_unknown\""),
            "gateway_unknown",
        );
        rejected_because(&echo_with("echo_polls", "0"), "never waited for");
    }

    #[test]
    fn rejects_an_answer_to_a_question_this_kernel_did_not_ask() {
        // A reply carrying someone else's identifier is a reply, not an
        // answer. On a shared segment both exist.
        rejected_because(
            &echo_with("echo_identifier", "4660"),
            "answer to identifier 0x1234; this kernel asked as 0x4558",
        );
        rejected_because(
            &echo_with("echo_sequence", "2"),
            "answer to sequence 2; this kernel asked 1",
        );
        // Right headers, mangled payload: the one failure that would read as
        // success if the payload were not checked.
        rejected_because(
            &echo_with("echo_payload_intact", "false"),
            "replied without echoing",
        );
        rejected_because(
            &echo_with("echo_bytes_returned", "64"),
            "64 bytes back; a header, a frame and a forty-four byte packet is 70",
        );
    }

    #[test]
    fn rejects_a_gateway_that_is_nobody_or_is_us() {
        rejected_because(
            &echo_with("gateway_known", "false"),
            "gateway's address was never learned",
        );
        rejected_because(
            &echo_with("gateway", "\"00:00:00:00:00:00\""),
            "which no host has",
        );
        rejected_because(&echo_with("gateway", "\"52:55:0a\""), "six hex octets");
        // The interface's own address: a packet addressed to ourselves never
        // leaves the machine, which would make the whole exchange a loopback
        // wearing a round trip's clothes.
        rejected_because(
            &echo_with("gateway", "\"52:54:00:12:34:56\""),
            "this interface's own address, so nothing left the machine",
        );
    }

    #[test]
    fn rejects_a_run_whose_echo_record_never_arrived_or_arrived_twice() {
        let without = format!(
            "{}\n{}\n{}\n{}\n{}",
            valid_function(),
            valid_queue(),
            valid_buffers(),
            valid_ready(),
            valid_transmit()
        );
        assert!(verify_transcript(&without).is_err());
        let doubled = format!("{}\n{}", valid_transcript(), valid_echo());
        assert!(verify_transcript(&doubled).is_err());
    }

    #[test]
    fn rejects_a_datapath_that_stalled_partway_through() {
        // Finishing fewer exchanges than were wanted is what a queue that
        // works once looks like: it runs until the buffers are gone.
        rejected_because(
            &transmit_with("exchanges_completed", "5"),
            "finished 5 of 8 exchanges, so the datapath stalled",
        );
        rejected_because(
            &transmit_with("exchanges_completed", "0"),
            "finished 0 of 8 exchanges",
        );
        rejected_because(
            &transmit_with("receive_used_refusal", "\"receive_never_arrived\""),
            "receive_never_arrived",
        );
    }

    #[test]
    fn rejects_a_test_too_small_to_prove_refilling() {
        // The shape of the test before its result: with no more exchanges than
        // buffers, every reply fits in a buffer that was never given back, so
        // finishing them all would say nothing about refilling. This refuses
        // the measurement, not the device.
        for wanted in ["4", "3", "1"] {
            rejected_because(
                &transmit_fields(&[
                    ("exchanges_wanted", wanted),
                    ("exchanges_completed", wanted),
                    ("replies_received", wanted),
                ]),
                "proves nothing about refilling",
            );
        }
    }

    #[test]
    fn rejects_counts_that_do_not_add_up_to_a_refilled_queue() {
        // Eight exchanges over four buffers needs four reuses; fewer means
        // replies landed somewhere other than a buffer that came back.
        rejected_because(
            &transmit_with("descriptors_reused", "0"),
            "0 buffers refilled and reused; 8 exchanges over 4 buffers needs 4",
        );
        rejected_because(
            &transmit_with("descriptors_reused", "3"),
            "3 buffers refilled and reused",
        );
        // And over eight exchanges the device should have come round to every
        // buffer, not favoured a few.
        rejected_because(
            &transmit_with("buffers_in_use", "2"),
            "filled 2 of 4 buffers",
        );
        rejected_because(
            &transmit_with("replies_received", "7"),
            "reports 7 replies to 8 exchanges",
        );
    }

    #[test]
    fn rejects_a_run_whose_transmit_record_never_arrived_or_arrived_twice() {
        let without = format!(
            "{}\n{}\n{}\n{}",
            valid_function(),
            valid_queue(),
            valid_buffers(),
            valid_ready()
        );
        assert!(verify_transcript(&without).is_err());
        let doubled = format!("{}\n{}", valid_transcript(), valid_transmit());
        assert!(verify_transcript(&doubled).is_err());
    }

    #[test]
    fn rejects_a_driver_that_did_not_reach_the_ready_status() {
        // Every bit the specification has the driver set, in turn. A status
        // missing any of them is a device that did not follow the handshake,
        // whatever this kernel believes about it.
        for missing in [1u64, 2, 4, 8] {
            let status = 15 & !missing;
            rejected_because(
                &ready_with("status", &status.to_string()),
                "a ready driver holds",
            );
        }
        // Both failure bits, even alongside a status that otherwise looks ready.
        rejected_because(&ready_with("status", "79"), "failed or asked to be reset");
        rejected_because(&ready_with("status", "143"), "failed or asked to be reset");
        rejected_because(
            &ready_with("driver_ok", "false"),
            "not ready and gave no reason",
        );
        rejected_because(
            &ready_with("ready_refusal", "\"notify_region_unreachable\""),
            "notify_region_unreachable",
        );
    }

    #[test]
    fn rejects_a_doorbell_that_is_not_where_the_device_published_it() {
        // The multiplier comes from the function record and the offset from
        // the readiness record, so the product is recomputed from two values
        // the device published rather than read from one the kernel wrote.
        rejected_because(
            &ready_with("notify_written_at", "4"),
            "wrote the doorbell at 4",
        );
        // An offset of one with the device's multiplier of four is four, so a
        // written offset of four is right for that offset and wrong for zero.
        let moved = ready_with("notify_offset", "1");
        rejected_because(&moved, "times its multiplier 4 is 4");
        rejected_because(
            &ready_with("queue_announced", "false"),
            "did not announce the queue",
        );
    }

    #[test]
    fn rejects_a_device_that_touched_what_it_was_not_given() {
        // More used entries than buffers offered: the device reporting work on
        // a descriptor that was never published.
        // The used index counts completions, not outstanding buffers, so it
        // passes the buffer count over several exchanges. What it must match is
        // this kernel's own count of exchanges, written in the other record.
        rejected_because(
            &ready_with("used_index", "5"),
            "published 5 receive completions but this kernel finished 8 exchanges",
        );
        // Any count that is not the exchange count is a disagreement between
        // the device and this kernel about the same events.
        rejected_because(
            &ready_with("used_index", "9"),
            "published 9 receive completions but this kernel finished 8 exchanges",
        );
        // The first buffer's head is no longer evidence either way: a received
        // frame begins with twelve zero bytes of device header, so a buffer
        // holding a packet still reads as cleared at its head.
        verify_transcript(&ready_with("first_buffer_clear", "false")).unwrap();
        rejected_because(
            &ready_with("device_rejected_queue", "true"),
            "rejected the queue",
        );
    }

    #[test]
    fn rejects_a_run_whose_readiness_record_never_arrived_or_arrived_twice() {
        let without = format!(
            "{}\n{}\n{}",
            valid_function(),
            valid_queue(),
            valid_buffers()
        );
        assert!(verify_transcript(&without).is_err());
        let doubled = format!("{}\n{}", valid_transcript(), valid_ready());
        assert!(verify_transcript(&doubled).is_err());
    }

    #[test]
    fn rejects_buffers_that_overlap_the_queue_they_are_offered_through() {
        // The queue in the valid records sits at 0x182000 for two frames, so a
        // buffer at its base would have the device writing packets over the
        // descriptor table that directs it. This is the failure a device that
        // is already bus mastering could not be talked out of.
        rejected_because(
            &buffers_with("first_buffer_address", "1585152"),
            "over the descriptors that direct it",
        );
        // Also caught when the buffers start below the queue and run into it.
        rejected_because(
            &buffers_with("first_buffer_address", "1581056"),
            "over the descriptors that direct it",
        );
        // Abutting the queue exactly is allowed, and is what the kernel does.
        verify_transcript(&buffers_with("first_buffer_address", "1593344")).unwrap();
    }

    #[test]
    fn rejects_an_offer_the_ring_does_not_match_or_the_kernel_refused() {
        // The index is the publication: counting more or fewer entries than
        // were described would offer the device a descriptor never written.
        rejected_because(
            &buffers_with("available_index", "3"),
            "must count exactly what was written",
        );
        rejected_because(
            &buffers_with("available_index", "5"),
            "must count exactly what was written",
        );
        rejected_because(
            &buffers_with("offer_refusal", "\"ring_refused\""),
            "refused to offer buffers: ring_refused",
        );
        rejected_because(&buffers_with("buffers_offered", "0"), "offered no buffers");
    }

    #[test]
    fn rejects_an_offer_that_does_not_account_for_the_frames_it_took() {
        // Frames taken but not offered would be memory handed to the device
        // and never described, which the record would not otherwise show.
        rejected_because(&buffers_with("buffer_frames", "8"), "one whole frame each");
        rejected_because(
            &buffers_with("buffer_length", "2048"),
            "one whole frame each",
        );
        rejected_because(
            &buffers_with("first_buffer_address", "1593345"),
            "did not come from the frame allocator",
        );
        rejected_because(
            &buffers_with("first_buffer_address", "0"),
            "did not come from",
        );
    }

    #[test]
    fn rejects_a_driver_that_declared_itself_ready() {
        // Nothing in this sequence sets DRIVER_OK. While it is clear the
        // device may not read the queue, which is what makes the claim that
        // these buffers are untouched checkable at all.
        rejected_because(
            &buffers_with("driver_ok", "true"),
            "reports the driver ready",
        );
    }

    #[test]
    fn rejects_a_run_whose_buffers_record_never_arrived_or_arrived_twice() {
        let without = format!("{}\n{}\n{}", valid_function(), valid_queue(), valid_ready());
        assert!(verify_transcript(&without).is_err());
        let doubled = format!("{}\n{}", valid_transcript(), valid_buffers());
        assert!(verify_transcript(&doubled).is_err());
    }

    #[test]
    fn rejects_a_run_whose_queue_record_never_arrived_or_arrived_twice() {
        // The function record alone used to be the whole proof, so a build
        // that silently stopped installing queues would otherwise still pass.
        assert!(verify_transcript(&valid_function()).is_err());
        let doubled = format!("{}\n{}", valid_transcript(), valid_queue());
        assert!(verify_transcript(&doubled).is_err());
    }

    #[test]
    fn rejects_bus_mastering_that_did_not_follow_an_enabled_queue() {
        // This is the ordering property the gate exists to hold, and the one
        // failure that would matter on real hardware: a device permitted to
        // write to memory with no queue it confirmed.
        rejected_because(
            &queue_with("queue_enabled", "false"),
            "the grant must come after the queue",
        );
        // The same fault seen from the other side: this kernel granted it,
        // with no enabled queue to justify the grant. Reached only when the
        // device is not currently mastering, so both branches are exercised.
        rejected_because(
            &queue_fields(&[
                ("queue_enabled", "false"),
                ("bus_master_on", "false"),
                ("bus_master_granted", "true"),
            ]),
            "granted bus mastering without an enabled queue",
        );
    }

    #[test]
    fn rejects_a_queue_the_device_cannot_reach_or_refused() {
        // Installed but not mastering: the device holds an address it is not
        // permitted to use, which is a silent dead end rather than a success.
        rejected_because(
            &queue_with("bus_master_on", "false"),
            "it cannot reach the queue it was given",
        );
        // A refusal alongside an enabled queue is two answers in one record.
        rejected_because(
            &queue_with("install_refusal", "\"region_too_short\""),
            "refused to install a queue: region_too_short",
        );
    }

    #[test]
    fn rejects_addresses_that_are_not_where_the_specification_puts_them() {
        // Each structure is checked against an offset recomputed from the
        // queue size, so moving any one of them is caught.
        rejected_because(
            &queue_with("descriptor_address", "1585153"),
            "not frame aligned",
        );
        rejected_because(
            &queue_with("available_address", "1589249"),
            "the specification puts it 4096 bytes after the descriptor table",
        );
        rejected_because(
            &queue_with("used_address", "1589769"),
            "the specification puts it 4616 bytes after the descriptor table",
        );
        // Zero is how a device reports no queue at all.
        for field in ["descriptor_address", "available_address", "used_address"] {
            rejected_because(&queue_with(field, "0"), "of zero");
        }
        // Aligned to sixteen bytes but not to a frame, so it cannot have come
        // from the frame allocator however well it suits the descriptors.
        rejected_because(
            &queue_with("descriptor_address", "1585168"),
            "not frame aligned",
        );
    }

    #[test]
    fn rejects_a_frame_count_that_does_not_match_the_bytes_needed() {
        // Too few frames means the device was given a queue reaching past the
        // memory that was actually taken for it.
        rejected_because(&queue_with("queue_frames", "1"), "2 is what that needs");
        // More frames than the queue needs is also wrong: the gate must not
        // take memory it does not use.
        rejected_because(&queue_with("queue_frames", "3"), "2 is what that needs");
    }

    #[test]
    fn rejects_a_queue_size_the_addresses_no_longer_fit() {
        // Changing the size in the function record changes every recomputed
        // offset, so the queue record's addresses must stop agreeing. This is
        // what proves the offsets are derived rather than read back.
        let moved = valid_transcript()
            .replace(r#""queue_size":256"#, r#""queue_size":128"#)
            .replace(
                r#""queue_total_length":6670"#,
                r#""queue_total_length":3342"#,
            );
        assert!(verify_transcript(&moved).is_err());
    }
}
