// Copyright (C) MMVIII - MMXXVI Execute Software. All rights reserved.
// SPDX-License-Identifier: MIT

//! Check the network status emitted by a boot without a virtio NIC.
//! Real-device and probe boots have their own independent oracles.

use super::{armed_event, clock_event, event, expiry_event, question_event, renewal_event};
use crate::{
    json_parser, record_string, require_bool, require_control_header, require_number,
    require_string, required_number, structured_record,
};
use std::borrow::Cow;

const order: [&str; 6] = [
    event,
    armed_event,
    question_event,
    clock_event,
    expiry_event,
    renewal_event,
];

pub(super) fn without_records(transcript: &str) -> Result<Cow<'_, str>, String> {
    if !transcript.contains(event) {
        return Ok(Cow::Borrowed(transcript));
    }
    let mut output = String::with_capacity(transcript.len());
    let mut seen = 0;
    let mut previous = String::new();
    let mut booted = false;
    let mut interrupts = false;
    for line in transcript.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            output.push_str(line);
            continue;
        }
        let record = json_parser::new(trimmed).parse_record()?;
        let name = record_string(&record, "event").unwrap_or_default();
        // The first observation is between memory and display. Only boots
        // that start external interrupts emit the five later observations.
        if (previous == event && !matches!(name, "boot.display.ready" | "boot.display.fallback"))
            || (previous == renewal_event && name != "kernel.interrupts.ready")
            || ((2..order.len()).contains(&seen) && name != order[seen])
        {
            return Err(format!("incomplete network boot report before {name}"));
        }
        if name.starts_with(event) {
            if line.trim_end_matches(['\r', '\n']).len() > 4096
                || order.get(seen) != Some(&name)
                || (seen == 0 && previous != "kernel.memory.ready")
                || (seen == 1 && !booted)
                || interrupts
            {
                return Err(format!("unexpected network boot record {name}"));
            }
            validate(&record, name)?;
            seen += 1;
        } else {
            booted |= name == "boot.ready";
            interrupts |= name == "kernel.interrupts.ready";
            output.push_str(line);
        }
        previous.clear();
        previous.push_str(name);
    }
    if seen != 0 && (!booted || seen != if interrupts { order.len() } else { 1 }) {
        return Err("incomplete network boot report".into());
    }
    Ok(Cow::Owned(output))
}

fn validate(record: &structured_record, name: &str) -> Result<(), String> {
    let number = |key| required_number(record, name, key);
    let check = |numbers: &[(&str, u64)], flags: &[(&str, bool)], strings: &[(&str, &str)]| {
        let keys = numbers
            .iter()
            .map(|p| p.0)
            .chain(flags.iter().map(|p| p.0))
            .chain(strings.iter().map(|p| p.0))
            .collect::<Vec<_>>();
        require_control_header(record, name, &keys)?;
        for &(key, value) in numbers {
            require_number(record, name, key, value)?;
        }
        for &(key, value) in flags {
            require_bool(record, name, key, value)?;
        }
        for &(key, value) in strings {
            require_string(record, name, key, value)?;
        }
        Ok(())
    };
    match name {
        event => check(
            &[("buffers", 0)],
            &[("opened", false), ("kept", false)],
            &[("refusal", "absent"), ("mac", "00:00:00:00:00:00")],
        ),
        armed_event => check(
            &[
                ("line", 255),
                ("serviced", 0),
                ("unreadable", 0),
                ("last_signal", 0),
            ],
            &[
                ("published", false),
                ("unmasked", false),
                ("pin_asserted", false),
                ("still_unmasked", false),
            ],
            &[],
        ),
        question_event => check(
            &[("frames", 0), ("polls", 0)],
            &[
                ("asked", false),
                ("answered", false),
                ("holder_matches_what_we_knew", false),
            ],
            &[("why_unasked", "no_address_of_ours")],
        ),
        clock_event => {
            // Clock readings vary with host scheduling. Bind their relationship
            // to the first sample and the bounded loop in the kernel.
            let before = number("before")?;
            let after = number("after")?;
            let reads = number("reads")?;
            if after <= before || !(1..=1 << 22).contains(&reads) {
                return Err("network boot clock failed to advance within budget".into());
            }
            check(
                &[
                    ("refusals", 0),
                    ("grants", reads + 1),
                    ("before", before),
                    ("after", after),
                    ("reads", reads),
                    ("ticks_a_second", 99),
                ],
                &[
                    ("reading_available", true),
                    ("refused_before_arming", false),
                    ("advanced", true),
                ],
                &[],
            )
        }
        expiry_event => {
            let elapsed = number("waited_ticks")?;
            let reads = number("reads")?;
            if elapsed <= 100 || !(1..=1 << 26).contains(&reads) {
                return Err("network boot did not wait out the packet lifetime".into());
            }
            check(
                &[
                    ("waiting_before", 1),
                    ("unknown_time_before", 0),
                    ("longest_wait_before", 0),
                    ("swept_early", 0),
                    ("waited_ticks", elapsed),
                    ("reads", reads),
                    ("swept", 1),
                    ("waiting_after", 0),
                    ("longest_wait_after", 0),
                    ("waits_for", 100),
                ],
                &[("reading_available", true), ("held_with_a_time", true)],
                &[],
            )
        }
        renewal_event => check(
            &[
                ("lease_seconds", 0),
                ("moment", 0),
                ("granted_again_for", 0),
                ("polls", 0),
                ("renewals", 0),
            ],
            &[
                ("lease_named", false),
                ("moment_is_known", false),
                ("asked", false),
                ("to_a_known_server", false),
                ("acknowledged", false),
            ],
            &[("refusal", "no_address_of_ours")],
        ),
        _ => Err(format!("unexpected network boot record {name}")),
    }
}

#[cfg(test)]
pub(crate) fn with_absent_device_records(transcript: &str) -> String {
    // Captured on a Q35 guest with no virtio network device.
    let mut lines = transcript.lines().collect::<Vec<_>>();
    lines.insert(5, r#"{"schema":1,"event":"kernel.network_device","level":"info","opened":false,"refusal":"absent","mac":"00:00:00:00:00:00","buffers":0,"kept":false}"#);
    if lines
        .get(8)
        .is_some_and(|line| line.contains("kernel.interrupts.ready"))
    {
        lines.splice(8..8, [
            r#"{"schema":1,"event":"kernel.network_device.armed","level":"info","published":false,"line":255,"unmasked":false,"serviced":0,"unreadable":0,"last_signal":0,"pin_asserted":false,"still_unmasked":false}"#,
            r#"{"schema":1,"event":"kernel.network_device.question","level":"info","asked":false,"why_unasked":"no_address_of_ours","frames":0,"answered":false,"holder_matches_what_we_knew":false,"polls":0}"#,
            r#"{"schema":1,"event":"kernel.network_device.clock","level":"info","reading_available":true,"refused_before_arming":false,"refusals":0,"grants":18908,"before":1,"after":2,"advanced":true,"reads":18907,"ticks_a_second":99}"#,
            r#"{"schema":1,"event":"kernel.network_device.expiry","level":"info","reading_available":true,"held_with_a_time":true,"waiting_before":1,"unknown_time_before":0,"longest_wait_before":0,"swept_early":0,"waited_ticks":101,"reads":1773820,"swept":1,"waiting_after":0,"longest_wait_after":0,"waits_for":100}"#,
            r#"{"schema":1,"event":"kernel.network_device.renewal","level":"info","lease_seconds":0,"lease_named":false,"moment_is_known":false,"moment":0,"asked":false,"to_a_known_server":false,"refusal":"no_address_of_ours","acknowledged":false,"granted_again_for":0,"polls":0,"renewals":0}"#,
        ]);
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const boot: &str = r#"{"event":"boot.kernel.enter"}
{"event":"kernel.fault_path.ready"}
{"event":"boot.omen.accepted"}
{"event":"boot.memory.map"}
{"event":"kernel.memory.ready"}
{"event":"boot.display.ready"}
{"event":"boot.ready"}"#;

    #[test]
    fn early_and_interrupt_boot_preserve_every_other_byte() {
        let full = format!("{boot}\n{{\"event\":\"kernel.interrupts.ready\"}}");
        for original in [boot, &full] {
            assert!(matches!(
                without_records(original).unwrap(),
                Cow::Borrowed(_)
            ));
            let current = with_absent_device_records(original);
            for eol in ["\n", "\r\n"] {
                let transcript = current.replace('\n', eol);
                assert_eq!(
                    without_records(&transcript).unwrap(),
                    original.replace('\n', eol)
                );
            }
        }
    }

    #[test]
    fn no_partial_duplicate_reordered_or_misplaced_network_evidence() {
        let original = format!("{boot}\n{{\"event\":\"kernel.interrupts.ready\"}}");
        let log = with_absent_device_records(&original);
        let lines = log.lines().collect::<Vec<_>>();
        assert_eq!(lines.len(), 14);
        for index in [5, 8, 9, 10, 11, 12] {
            let mut altered = lines.clone();
            altered.remove(index);
            assert!(without_records(&altered.join("\n")).is_err());
            let mut altered = lines.clone();
            altered.insert(index, lines[index]);
            assert!(without_records(&altered.join("\n")).is_err());
            let mut altered = lines.clone();
            altered.swap(index, index - 1);
            assert!(without_records(&altered.join("\n")).is_err());
        }
        let mut missing = lines.clone();
        missing.drain(8..13);
        assert!(without_records(&missing.join("\n")).is_err());
        assert!(without_records(&lines[..13].join("\n")).is_err());
        assert!(without_records(&format!("{log}\n{}", lines[5])).is_err());
    }

    #[test]
    fn absent_device_reports_require_the_exact_mode_and_consistent_clock() {
        let original = format!("{boot}\n{{\"event\":\"kernel.interrupts.ready\"}}");
        let log = with_absent_device_records(&original);
        for (old, new) in [
            (r#""refusal":"absent""#, r#""refusal":"busy""#),
            (r#""kept":false"#, r#""kept":true"#),
            (r#""line":255"#, r#""line":11"#),
            (r#""frames":0"#, r#""frames":1"#),
            (r#""after":2"#, r#""after":1"#),
            (r#""grants":18908"#, r#""grants":18907"#),
            (r#""waited_ticks":101"#, r#""waited_ticks":100"#),
            (r#""swept":1"#, r#""swept":0"#),
            (r#""renewals":0"#, r#""renewals":0,"extra":1"#),
            (r#""renewals":0"#, r#""renewals":0,"renewals":0"#),
            (
                "kernel.network_device.question",
                "kernel.network_device.speech",
            ),
        ] {
            let changed = log.replace(old, new);
            assert_ne!(log, changed);
            assert!(without_records(&changed).is_err(), "{old}");
        }
        let valid = log
            .replace(r#""before":1,"after":2"#, r#""before":50,"after":52"#)
            .replace(r#""grants":18908"#, r#""grants":11"#)
            .replace(r#""reads":18907"#, r#""reads":10"#)
            .replace(r#""waited_ticks":101"#, r#""waited_ticks":102"#);
        assert_eq!(without_records(&valid).unwrap(), original);
    }
}
