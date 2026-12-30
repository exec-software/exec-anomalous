//! Darwin guests run with no NIC. Check the kernel's device reports before
//! handing the common eight boot records to the existing native verifier.
use super::*;

pub(super) const network_records: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum source {
    live,
    replay,
}

pub(super) fn verify(
    records: &mut Vec<structured_record>,
    legacy_count: usize,
    origin: source,
) -> Result<bool, String> {
    let current = origin == source::live
        || records.get(5).and_then(|r| record_string(r, "event")) == Some("kernel.network_device");
    let expected = if current {
        legacy_count + network_records
    } else {
        legacy_count
    };
    if records.len() < expected {
        return Err("incomplete Darwin lifecycle".into());
    }
    // The parser caps current logs by profile. Discovery may include
    // additional write pairs only after the current boot reports.
    if !current && records.len() > expected {
        return Err("empty, padded, extra or oversized Darwin record".into());
    }
    if current {
        // The probe follows memory setup. The remaining reports fall between
        // boot.ready and kernel.interrupts.ready. Only remove verified records.
        verify_absent(&records[5])?;
        verify_armed(&records[8])?;
        verify_question(&records[9])?;
        verify_clock(&records[10])?;
        verify_expiry(&records[11])?;
        verify_renewal(&records[12])?;
        records.drain(8..13);
        records.remove(5);
    }
    native_manifest_smoke::verify_boot(&records[..8])?;
    Ok(current)
}

fn verify_absent(record: &structured_record) -> Result<(), String> {
    let event = "kernel.network_device";
    require_control_header(
        record,
        event,
        &["opened", "refusal", "mac", "buffers", "kept"],
    )?;
    require_bool(record, event, "opened", false)?;
    require_string(record, event, "refusal", "absent")?;
    require_string(record, event, "mac", "00:00:00:00:00:00")?;
    require_number(record, event, "buffers", 0)?;
    require_bool(record, event, "kept", false)
}

fn verify_armed(record: &structured_record) -> Result<(), String> {
    let event = "kernel.network_device.armed";
    require_control_header(
        record,
        event,
        &[
            "published",
            "line",
            "unmasked",
            "serviced",
            "unreadable",
            "last_signal",
            "pin_asserted",
            "still_unmasked",
        ],
    )?;
    for key in ["published", "unmasked", "pin_asserted", "still_unmasked"] {
        require_bool(record, event, key, false)?;
    }
    for key in ["serviced", "unreadable", "last_signal"] {
        require_number(record, event, key, 0)?;
    }
    require_number(record, event, "line", 255)
}

fn verify_question(record: &structured_record) -> Result<(), String> {
    let event = "kernel.network_device.question";
    require_control_header(
        record,
        event,
        &[
            "asked",
            "why_unasked",
            "frames",
            "answered",
            "holder_matches_what_we_knew",
            "polls",
        ],
    )?;
    for key in ["asked", "answered", "holder_matches_what_we_knew"] {
        require_bool(record, event, key, false)?;
    }
    require_string(record, event, "why_unasked", "no_address_of_ours")?;
    require_number(record, event, "frames", 0)?;
    require_number(record, event, "polls", 0)
}

fn verify_clock(record: &structured_record) -> Result<(), String> {
    let event = "kernel.network_device.clock";
    require_control_header(
        record,
        event,
        &[
            "reading_available",
            "refused_before_arming",
            "refusals",
            "grants",
            "before",
            "after",
            "advanced",
            "reads",
            "ticks_a_second",
        ],
    )?;
    require_bool(record, event, "reading_available", true)?;
    require_bool(record, event, "refused_before_arming", false)?;
    require_number(record, event, "refusals", 0)?;
    require_number(record, event, "ticks_a_second", 99)?;
    require_bool(record, event, "advanced", true)?;
    let reads = required_number(record, event, "reads")?;
    if !(1..=1 << 22).contains(&reads)
        || required_number(record, event, "after")? <= required_number(record, event, "before")?
    {
        return Err("Darwin network clock did not advance within the read budget".into());
    }
    // One initial sample followed by the polling loop in network_clock.
    require_number(record, event, "grants", reads + 1)
}

fn verify_expiry(record: &structured_record) -> Result<(), String> {
    let event = "kernel.network_device.expiry";
    require_control_header(
        record,
        event,
        &[
            "reading_available",
            "held_with_a_time",
            "waiting_before",
            "unknown_time_before",
            "longest_wait_before",
            "swept_early",
            "waited_ticks",
            "reads",
            "swept",
            "waiting_after",
            "longest_wait_after",
            "waits_for",
        ],
    )?;
    require_bool(record, event, "reading_available", true)?;
    require_bool(record, event, "held_with_a_time", true)?;
    require_number(record, event, "waiting_before", 1)?;
    require_number(record, event, "swept", 1)?;
    for key in [
        "unknown_time_before",
        "longest_wait_before",
        "swept_early",
        "waiting_after",
        "longest_wait_after",
    ] {
        require_number(record, event, key, 0)?;
    }
    require_number(record, event, "waits_for", 100)?;
    if required_number(record, event, "waited_ticks")? <= 100
        || !(1..=1 << 26).contains(&required_number(record, event, "reads")?)
    {
        return Err("Darwin network expiry did not finish within the read budget".into());
    }
    Ok(())
}

fn verify_renewal(record: &structured_record) -> Result<(), String> {
    let event = "kernel.network_device.renewal";
    require_control_header(
        record,
        event,
        &[
            "lease_seconds",
            "lease_named",
            "moment_is_known",
            "moment",
            "asked",
            "to_a_known_server",
            "refusal",
            "acknowledged",
            "granted_again_for",
            "polls",
            "renewals",
        ],
    )?;
    for key in [
        "lease_named",
        "moment_is_known",
        "asked",
        "to_a_known_server",
        "acknowledged",
    ] {
        require_bool(record, event, key, false)?;
    }
    for key in [
        "lease_seconds",
        "moment",
        "granted_again_for",
        "polls",
        "renewals",
    ] {
        require_number(record, event, key, 0)?;
    }
    require_string(record, event, "refusal", "no_address_of_ours")
}
