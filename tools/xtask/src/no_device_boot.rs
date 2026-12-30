// Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
// SPDX-License-Identifier: MIT

//! Check the no-NIC QEMU boot reports before passing the remaining serial
//! bytes to the profile's original lifecycle, framing and privacy checks.

use super::*;

// Historical replay alone admits the original complete boot prefix. A
// partial current sequence cannot fall back to the legacy validator.
pub(super) fn replay(
    transcript: &str,
    interrupts: bool,
) -> Result<std::borrow::Cow<'_, str>, String> {
    if let Some(line) = transcript.lines().nth(5)
        && let Ok(record) = json_parser::new(line).parse_record()
        && record_string(&record, "event") == Some("boot.display.ready")
    {
        return Ok(std::borrow::Cow::Borrowed(transcript));
    }
    verify(transcript, interrupts).map(std::borrow::Cow::Owned)
}

pub(super) fn verify(transcript: &str, interrupts: bool) -> Result<String, String> {
    // Parser diagnostics can include caller-provided values and field names.
    // The profile's privacy checks have not yet run at this boundary.
    verify_reports(transcript, interrupts).map_err(|_| {
        "serial boot reports for a guest without a network device were rejected".into()
    })
}

fn verify_reports(transcript: &str, interrupts: bool) -> Result<String, String> {
    let ending = if transcript.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut output = String::with_capacity(transcript.len());
    let mut boot = expected_interrupt_serial_events[..if interrupts { 8 } else { 7 }].iter();
    for (slot, frame) in transcript.split_inclusive('\n').enumerate() {
        let line = frame
            .strip_suffix(ending)
            .ok_or_else(|| format!("missing or mixed serial terminator on line {}", slot + 1))?;
        if line.contains('\r') || line.is_empty() {
            return Err(format!("invalid serial framing on line {}", slot + 1));
        }
        let record = json_parser::new(line)
            .parse_record()
            .map_err(|error| format!("invalid serial line {}: {error}", slot + 1))?;
        let event = required_string(&record, "serial record", "event")?;

        // These positions are in the original transcript. Early proofs exit
        // before the kernel enables interrupts and emits the second group.
        if slot == 5 || (interrupts && (8..=12).contains(&slot)) {
            let fields = supervised_renderer_canonical_fields(line)?;
            match slot {
                5 => verify_absent(&record, &fields)?,
                8 => verify_armed(&record, &fields)?,
                9 => verify_question(&record, &fields)?,
                10 => verify_clock(&record, &fields)?,
                11 => verify_expiry(&record, &fields)?,
                12 => verify_renewal(&record, &fields)?,
                _ => unreachable!(),
            }
            continue;
        }
        if let Some(expected) = boot.next() {
            require_string(&record, event, "event", expected)?;
        }
        if event.starts_with("kernel.network_device") {
            return Err(format!(
                "unexpected network event `{event}` on line {}",
                slot + 1
            ));
        }
        output.push_str(frame);
    }
    if let Some(missing) = boot.next() {
        return Err(format!("incomplete boot, missing `{missing}`"));
    }
    Ok(output)
}

fn report_header(
    record: &structured_record,
    fields: &[&str],
    event: &str,
    keys: &[&str],
) -> Result<(), String> {
    require_control_header(record, event, keys)?;
    if !fields.starts_with(&["schema", "event", "level"]) || &fields[3..] != keys {
        return Err(format!("event `{event}` has noncanonical field order"));
    }
    Ok(())
}

fn verify_absent(record: &structured_record, fields: &[&str]) -> Result<(), String> {
    let event = "kernel.network_device";
    report_header(
        record,
        fields,
        event,
        &["opened", "refusal", "mac", "buffers", "kept"],
    )?;
    require_bool(record, event, "opened", false)?;
    require_string(record, event, "refusal", "absent")?;
    require_string(record, event, "mac", "00:00:00:00:00:00")?;
    require_number(record, event, "buffers", 0)?;
    require_bool(record, event, "kept", false)
}

fn verify_armed(record: &structured_record, fields: &[&str]) -> Result<(), String> {
    let event = "kernel.network_device.armed";
    report_header(
        record,
        fields,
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

fn verify_question(record: &structured_record, fields: &[&str]) -> Result<(), String> {
    let event = "kernel.network_device.question";
    report_header(
        record,
        fields,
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

fn verify_clock(record: &structured_record, fields: &[&str]) -> Result<(), String> {
    let event = "kernel.network_device.clock";
    report_header(
        record,
        fields,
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
        return Err("network clock did not advance within the read budget".into());
    }
    // One initial sample followed by the polling loop in network_clock.
    require_number(record, event, "grants", reads + 1)
}

fn verify_expiry(record: &structured_record, fields: &[&str]) -> Result<(), String> {
    let event = "kernel.network_device.expiry";
    report_header(
        record,
        fields,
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
        return Err("network expiry did not finish within the read budget".into());
    }
    Ok(())
}

fn verify_renewal(record: &structured_record, fields: &[&str]) -> Result<(), String> {
    let event = "kernel.network_device.renewal";
    report_header(
        record,
        fields,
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

#[cfg(test)]
pub(super) use tests::with_absent_device_records;

#[cfg(test)]
mod tests {
    use super::*;

    // Captured from an interrupt-smoke boot without a NIC.
    const boot: [&str; 14] = [
        r#"{"schema":1,"event":"boot.kernel.enter","level":"info","arch":"x86_64"}"#,
        r#"{"schema":1,"event":"kernel.fault_path.ready","level":"info","vectors":32,"tss":true,"double_fault_ist":1,"nmi_ist":2,"nmi_masked":true}"#,
        r#"{"schema":1,"event":"boot.omen.accepted","level":"info","version":2,"boot_drive":128}"#,
        r#"{"schema":1,"event":"boot.memory.map","level":"info","regions":9,"usable_bytes":266682368}"#,
        r#"{"schema":1,"event":"kernel.memory.ready","level":"info","frame_size":4096,"address_limit":4294967296,"total_frames":1048576,"free_frames":65108,"unavailable_frames":983468,"data_owned_frames":0,"table_owned_frames":0}"#,
        r#"{"schema":1,"event":"kernel.network_device","level":"info","opened":false,"refusal":"absent","mac":"00:00:00:00:00:00","buffers":0,"kept":false}"#,
        r#"{"schema":1,"event":"boot.display.ready","level":"info","width":1024,"height":768,"pitch":3072,"bpp":24}"#,
        r#"{"schema":1,"event":"boot.ready","level":"info","control_abi":"0.1","framebuffer":true}"#,
        r#"{"schema":1,"event":"kernel.network_device.armed","level":"info","published":false,"line":255,"unmasked":false,"serviced":0,"unreadable":0,"last_signal":0,"pin_asserted":false,"still_unmasked":false}"#,
        r#"{"schema":1,"event":"kernel.network_device.question","level":"info","asked":false,"why_unasked":"no_address_of_ours","frames":0,"answered":false,"holder_matches_what_we_knew":false,"polls":0}"#,
        r#"{"schema":1,"event":"kernel.network_device.clock","level":"info","reading_available":true,"refused_before_arming":false,"refusals":0,"grants":527,"before":1,"after":2,"advanced":true,"reads":526,"ticks_a_second":99}"#,
        r#"{"schema":1,"event":"kernel.network_device.expiry","level":"info","reading_available":true,"held_with_a_time":true,"waiting_before":1,"unknown_time_before":0,"longest_wait_before":0,"swept_early":0,"waited_ticks":101,"reads":583881,"swept":1,"waiting_after":0,"longest_wait_after":0,"waits_for":100}"#,
        r#"{"schema":1,"event":"kernel.network_device.renewal","level":"info","lease_seconds":0,"lease_named":false,"moment_is_known":false,"moment":0,"asked":false,"to_a_known_server":false,"refusal":"no_address_of_ours","acknowledged":false,"granted_again_for":0,"polls":0,"renewals":0}"#,
        r#"{"schema":1,"event":"kernel.interrupts.ready","level":"info","backend":"legacy_pc","vector_base":32,"vector_count":16,"pit_input_hz":1193182,"pit_divisor":11932,"timebase_generation":1,"initial_master_mask":255,"initial_slave_mask":255,"master_mask":252,"slave_mask":255,"input_available":true,"input_source_generation":1,"input_queue_capacity":64,"nmi_masked":true,"if_enabled":true}"#,
    ];

    fn serial(rows: &[&str], ending: &str) -> String {
        rows.join(ending) + ending
    }

    // Extend an existing interrupt-profile fixture without changing any of
    // the profile's own boot or application records.
    pub(crate) fn with_absent_device_records(transcript: &str) -> String {
        let mut rows = transcript.lines().collect::<Vec<_>>();
        rows.insert(5, boot[5]);
        rows.splice(8..8, boot[8..13].iter().copied());
        serial(&rows, "\n")
    }

    #[test]
    fn both_profiles_keep_the_original_proof_bytes() {
        for ending in ["\r\n", "\n"] {
            for interrupts in [false, true] {
                let mut rows = boot[..if interrupts { 14 } else { 8 }].to_vec();
                rows.push(r#"{"event":"proof","literal":"preserve this"}"#);
                let raw = serial(&rows, ending);
                if interrupts {
                    rows.drain(8..13);
                }
                rows.remove(5);
                let retained = serial(&rows, ending);
                assert_eq!(verify(&raw, interrupts).unwrap(), retained);
                assert!(verify(&retained, interrupts).is_err());
                assert_eq!(replay(&raw, interrupts).unwrap(), retained);
                assert_eq!(replay(&retained, interrupts).unwrap(), retained);
                assert!(verify(&raw, !interrupts).is_err());
            }
        }
    }

    #[test]
    fn missing_duplicate_and_displaced_reports_fail() {
        for index in [5, 8, 9, 10, 11, 12] {
            let mut missing = boot.to_vec();
            missing.remove(index);
            assert!(verify(&serial(&missing, "\n"), true).is_err());
            let mut extra = boot.to_vec();
            extra.push(boot[index]);
            assert!(verify(&serial(&extra, "\n"), true).is_err());
            let mut swapped = boot;
            swapped.swap(index, index + 1);
            assert!(verify(&serial(&swapped, "\n"), true).is_err());
        }
    }

    #[test]
    fn malformed_frames_and_false_absence_fail() {
        let raw = serial(&boot, "\r\n");
        assert!(verify(raw.trim_end(), true).is_err());
        for (original, invalid) in [
            ("\r\n", "\n"),
            ("\r\n", "\r"),
            ("\r\n", "\r\n\r\n"),
            (r#""opened":false"#, r#""opened":true"#),
            (r#""refusal":"absent""#, r#""refusal":"busy""#),
            (r#""buffers":0"#, r#""buffers":0,"extra":0"#),
            (r#""buffers":0"#, r#""buffers":0,"buffers":0"#),
            (r#""buffers":0"#, r#""buffers": 0"#),
            (r#""buffers":0,"kept":false"#, r#""kept":false,"buffers":0"#),
            (r#""line":255"#, r#""line":3"#),
            (r#""answered":false"#, r#""answered":true"#),
            (r#""renewals":0"#, r#""renewals":1"#),
        ] {
            let modified = raw.replacen(original, invalid, 1);
            assert_ne!(modified, raw);
            assert!(verify(&modified, true).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn boot_errors_do_not_echo_private_values_or_field_names() {
        let raw = serial(&boot, "\n");
        let marker = format!("{:x}", control_private_payload[0]);
        for invalid in [
            raw.replace("absent", &marker),
            format!("{raw}{{\"{marker}\":1,\"{marker}\":2}}\n"),
        ] {
            let error = verify(&invalid, true).unwrap_err();
            assert!(!error.contains(&marker));
            assert_eq!(replay(&invalid, true).unwrap_err(), error);
        }
    }

    #[test]
    fn clock_and_expiry_use_the_kernel_read_budgets() {
        let raw = serial(&boot, "\n");
        for (original, replacement, allowed) in [
            ("\"after\":2", "\"after\":1", false),
            ("\"grants\":527", "\"grants\":526", false),
            ("\"waited_ticks\":101", "\"waited_ticks\":100", false),
            ("\"reads\":583881", "\"reads\":0", false),
            ("\"reads\":583881", "\"reads\":1", true),
            ("\"reads\":583881", "\"reads\":67108864", true),
            ("\"reads\":583881", "\"reads\":67108865", false),
        ] {
            let modified = raw.replace(original, replacement);
            assert_ne!(modified, raw);
            assert_eq!(verify(&modified, true).is_ok(), allowed, "{replacement}");
        }
        for reads in [0u64, 1, 1 << 22, (1 << 22) + 1] {
            let modified = raw
                .replace("\"grants\":527", &format!("\"grants\":{}", reads + 1))
                .replace("\"reads\":526", &format!("\"reads\":{reads}"));
            assert_eq!(
                verify(&modified, true).is_ok(),
                (1..=1 << 22).contains(&reads)
            );
        }
    }
}
