//! Observe the q35 boot controller while a separate, empty ICH9 exercises
//! ownership recovery. An empty optical drive supplies the occupied control.
//! No external storage, monitor, network peer or disk payload is required.

use super::*;

pub(super) const event_prefix: &str = "platform.dma.";
const controller: &str = "ich9-ahci,id=proof,addr=05.0";
const opt_in: &str = "name=opt/anomalous/dma-recovery,string=ich9-empty-v1";
const secondary_refusal: &str = r#"{"schema":1,"event":"platform.ahci.refused","level":"warn","address":2147493888,"reason":"controller_profile"}"#;
const recovered: &str = r#"{"schema":1,"event":"platform.dma.recovered","level":"info","address":2147493888,"port":0,"frames":1,"running":true,"release_blocked":true,"quarantined":true,"stopped":true,"restored":true,"scrubbed":true,"accounting_restored":true,"unmapped":true}"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum fixture {
    empty,
    occupied,
    missing,
    no_pat,
    no_opt_in,
}

const fixtures: [fixture; 5] = [
    fixture::empty,
    fixture::occupied,
    fixture::missing,
    fixture::no_pat,
    fixture::no_opt_in,
];

impl fixture {
    fn command(self, image: &Path) -> Result<Command, String> {
        let mut command = qemu_command(image)?;
        command.args([
            "-snapshot",
            "-display",
            "none",
            "-monitor",
            "none",
            "-smp",
            "2",
            "-nic",
            "none",
            "-drive",
            "if=ide,index=2,media=cdrom",
            "-device",
            "isa-debug-exit,iobase=0xf4,iosize=0x04",
        ]);
        if self != Self::missing {
            command.args(["-device", controller]);
        }
        if self != Self::no_opt_in {
            command.args(["-fw_cfg", opt_in]);
        }
        match self {
            // An optical drive has a SATA link even with the tray empty.
            Self::occupied => {
                command.args(["-device", "ide-cd,bus=proof.0"]);
            }
            Self::no_pat => {
                command.args(["-cpu", "qemu64,-pat"]);
            }
            _ => {}
        }
        Ok(command)
    }

    fn outcome(self) -> String {
        let reason = match self {
            Self::empty => return recovered.into(),
            Self::occupied => "occupied",
            Self::missing => "missing",
            Self::no_pat => "mapping_failed",
            Self::no_opt_in => "not_authorized",
        };
        format!(
            r#"{{"schema":1,"event":"platform.dma.refused","level":"warn","reason":"{reason}"}}"#
        )
    }

    fn verify(self, status: ExitStatus, transcript: &str) -> Result<(), String> {
        verify_smoke_output(status, transcript, platform_required_events)?;
        self.verify_records(transcript)
    }

    fn verify_records(self, transcript: &str) -> Result<(), String> {
        // Compare whole lines in order. A second result or a late refusal
        // must fail even if an earlier substring looked like a successful run.
        let mut records = transcript.lines().filter(|line| {
            [
                "platform.probe.",
                "platform.hpet.",
                "platform.ahci.",
                "platform.pci.scan",
                "platform.virtio.",
                event_prefix,
            ]
            .iter()
            .any(|key| line.contains(key))
        });
        let mut expect = |name: &str, expected: &str| {
            if records.next() == Some(expected) {
                Ok(())
            } else {
                Err(format!("missing, reordered or incorrect {name} record"))
            }
        };
        expect(
            "start",
            r#"{"schema":1,"event":"platform.probe.begin","level":"info","acpi":true,"pci":true,"apic":true,"virtio":true,"ahci":true}"#,
        )?;
        let (timer, boot) = if self == Self::no_pat {
            (platform_timer_refusal, platform_boot_refusal)
        } else {
            (platform_timer_capabilities, platform_boot_ports)
        };
        expect("timer", timer)?;
        if self != Self::missing {
            expect("secondary controller discovery", secondary_refusal)?;
        }
        expect("boot controller", boot)?;
        let functions = if self == Self::missing { 5 } else { 6 };
        let measured = functions - 1;
        expect(
            "PCI scan",
            &format!(
                r#"{{"schema":1,"event":"platform.pci.scan","level":"info","functions":{functions},"measured":{measured},"declined":1,"malformed_chains":0,"unstable":0}}"#
            ),
        )?;
        expect(
            "Virtio inventory",
            &format!(
                r#"{{"schema":1,"event":"platform.virtio.summary","level":"info","functions":{functions},"block":0,"network":0,"discovered":0,"mapped":0,"failed":0}}"#
            ),
        )?;
        expect("DMA outcome", &self.outcome())?;
        expect(
            "completion",
            r#"{"schema":1,"event":"platform.probe.end","level":"info","completed":true}"#,
        )?;
        if records.next().is_some() {
            return Err("unexpected records after DMA probe completion".into());
        }
        Ok(())
    }
}

pub(super) fn run(image: &Path) -> Result<(), String> {
    for case in fixtures {
        run_qemu_with_transcript(case.command(image)?, smoke_timeout, |status, transcript| {
            case.verify(status, transcript)
        })
        .map_err(|error| format!("DMA recovery fixture {case:?}: {error}"))?;
    }
    println!("DMA recovery passed on the empty ICH9 and refused all four control cases");
    Ok(())
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    for marker in [
        "dma_recovery",
        event_prefix,
        "opt/anomalous/dma-recovery",
        "ich9-empty-v1",
    ] {
        if symbols.contains(marker)
            || bytes
                .windows(marker.len())
                .any(|part| part == marker.as_bytes())
        {
            return Err("normal image retains DMA recovery proof code or data".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transcript(case: fixture) -> String {
        let mut lines = vec![
            r#"{"schema":1,"event":"platform.probe.begin","level":"info","acpi":true,"pci":true,"apic":true,"virtio":true,"ahci":true}"#,
            if case == fixture::no_pat {
                platform_timer_refusal
            } else {
                platform_timer_capabilities
            },
        ];
        if case != fixture::missing {
            lines.push(secondary_refusal);
        }
        lines.push(if case == fixture::no_pat {
            platform_boot_refusal
        } else {
            platform_boot_ports
        });
        if case == fixture::missing {
            lines.push(r#"{"schema":1,"event":"platform.pci.scan","level":"info","functions":5,"measured":4,"declined":1,"malformed_chains":0,"unstable":0}"#);
            lines.push(r#"{"schema":1,"event":"platform.virtio.summary","level":"info","functions":5,"block":0,"network":0,"discovered":0,"mapped":0,"failed":0}"#);
        } else {
            lines.push(r#"{"schema":1,"event":"platform.pci.scan","level":"info","functions":6,"measured":5,"declined":1,"malformed_chains":0,"unstable":0}"#);
            lines.push(r#"{"schema":1,"event":"platform.virtio.summary","level":"info","functions":6,"block":0,"network":0,"discovered":0,"mapped":0,"failed":0}"#);
        }
        lines.push(match case {
            fixture::empty => recovered,
            fixture::occupied => r#"{"schema":1,"event":"platform.dma.refused","level":"warn","reason":"occupied"}"#,
            fixture::missing => r#"{"schema":1,"event":"platform.dma.refused","level":"warn","reason":"missing"}"#,
            fixture::no_pat => r#"{"schema":1,"event":"platform.dma.refused","level":"warn","reason":"mapping_failed"}"#,
            fixture::no_opt_in => r#"{"schema":1,"event":"platform.dma.refused","level":"warn","reason":"not_authorized"}"#,
        });
        lines.push(r#"{"schema":1,"event":"platform.probe.end","level":"info","completed":true}"#);
        lines.join("\r\n")
    }

    #[cfg(unix)]
    #[test]
    fn exit_and_platform_readiness_are_independently_required() {
        use std::os::unix::process::ExitStatusExt;

        let case = fixture::empty;
        let records = transcript(case);
        let remaining = platform_required_events
            .iter()
            .filter(|event| !records.contains(**event))
            .copied()
            .collect::<Vec<_>>();
        let valid = format!("{}\n{records}", remaining.join("\n"));
        let success = ExitStatus::from_raw(qemu_success_status << 8);
        case.verify(success, &valid).unwrap();
        assert!(case.verify(success, &records).is_err());
        assert!(case.verify(ExitStatus::from_raw(0), &valid).is_err());
    }

    #[test]
    fn each_case_requires_its_own_complete_ordered_evidence() {
        for case in fixtures {
            let valid = transcript(case);
            for other in fixtures {
                assert_eq!(other.verify_records(&valid).is_ok(), case == other);
            }
            for line in valid.lines() {
                assert!(case.verify_records(&valid.replace(line, "")).is_err());
                assert!(
                    case.verify_records(&valid.replace(line, &format!("{line}\n{line}")))
                        .is_err()
                );
                assert!(
                    case.verify_records(&valid.replace(line, &format!("{line}extra")))
                        .is_err()
                );
            }
            let mut reversed = valid.lines().collect::<Vec<_>>();
            reversed.reverse();
            assert!(case.verify_records(&reversed.join("\n")).is_err());
            assert!(
                case.verify_records(&format!("{valid}\n{recovered}"))
                    .is_err()
            );
        }
    }

    #[test]
    fn no_partial_or_foreign_recovery_satisfies_the_empty_case() {
        let valid = transcript(fixture::empty);
        for flag in [
            "running",
            "release_blocked",
            "quarantined",
            "stopped",
            "restored",
            "scrubbed",
            "accounting_restored",
            "unmapped",
        ] {
            let bad = valid.replace(&format!(r#""{flag}":true"#), &format!(r#""{flag}":false"#));
            assert!(fixture::empty.verify_records(&bad).is_err());
        }
        for (old, new) in [
            ("2147493888", "2147547648"),
            (r#""frames":1"#, r#""frames":2"#),
            (r#""linked":5"#, r#""linked":1"#),
        ] {
            assert!(
                fixture::empty
                    .verify_records(&valid.replace(old, new))
                    .is_err()
            );
        }
    }

    #[test]
    fn commands_keep_only_the_boot_disk_and_empty_optical_drives() {
        for case in fixtures {
            let command = case.command(Path::new("proof.img")).unwrap();
            let args: Vec<_> = command.get_args().map(|s| s.to_str().unwrap()).collect();
            let values = |option: &str| {
                args.windows(2)
                    .filter(|a| a[0] == option)
                    .map(|a| a[1])
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                values("-drive"),
                ["format=raw,file=proof.img", "if=ide,index=2,media=cdrom"]
            );
            assert_eq!(values("-nic"), ["none"]);
            assert_eq!(values("-monitor"), ["none"]);
            assert!(args.contains(&"-snapshot"));
            assert_eq!(
                values("-device").contains(&controller),
                case != fixture::missing
            );
            assert_eq!(
                values("-device").contains(&"ide-cd,bus=proof.0"),
                case == fixture::occupied
            );
            assert_eq!(
                values("-fw_cfg").contains(&opt_in),
                case != fixture::no_opt_in
            );
            assert_eq!(
                values("-cpu").contains(&"qemu64,-pat"),
                case == fixture::no_pat
            );
        }
    }

    #[test]
    fn normal_and_discovery_only_profiles_exclude_recovery() {
        verify_absent("kernel_main", b"no probe").unwrap();
        assert!(verify_absent("dma_recovery", b"").is_err());
        for marker in [event_prefix, "ich9-empty-v1", "opt/anomalous/dma-recovery"] {
            assert!(verify_absent("", marker.as_bytes()).is_err());
        }
        let probe = format!(
            "{platform_timer_capabilities}\n{platform_boot_ports}\n{}",
            [r#"{"event":"platform.virtio.device","mapped":false,"initialized":false}"#; 2]
                .join("\n")
        );
        verify_probe_devices(&probe, platform_fixture::transitional).unwrap();
        assert!(
            verify_probe_devices(
                &format!("{probe}\n{recovered}"),
                platform_fixture::transitional
            )
            .is_err()
        );
    }
}
