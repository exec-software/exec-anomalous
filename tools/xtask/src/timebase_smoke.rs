//! Verify a temporary q35 calibration without selecting a new tick source.
use super::*;
const start: &str = r#"{"schema":1,"event":"platform.tsc.calibrated","level":"info","reference_hz":100000000,"frequency_hz":"#;
const end: &str = r#","samples":3,"restored":true,"unmapped":true,"delivery":"pit"}"#;

fn verify(transcript: &str, refusal: Option<&str>) -> Result<(), String> {
    let mut records = transcript.lines().filter(|s| s.contains("platform.tsc."));
    let first = records.next().ok_or("missing TSC outcome")?;
    if records.next().is_some()
        || transcript.contains("platform.routing.")
        || transcript.contains("platform.dma.")
    {
        return Err("unexpected timebase diagnostic activity".into());
    }
    if let Some(reason) = refusal {
        let expected = format!(
            r#"{{"schema":1,"event":"platform.tsc.refused","level":"warn","reason":"{reason}","delivery":"pit"}}"#
        );
        if first == expected {
            return Ok(());
        }
    } else if let Some(digits) = first.strip_prefix(start).and_then(|s| s.strip_suffix(end))
        && let Ok(hz) = digits.parse::<u64>()
        && (100_000_000..=5_000_000_000).contains(&hz)
        && hz.to_string() == digits
    {
        return Ok(());
    }
    Err("invalid frequency, outcome or delivery path".into())
}

pub(super) fn run(image: &Path) -> Result<(), String> {
    for reason in [
        None,
        Some("not_authorized"),
        Some("hpet_absent"),
        Some("mapping_failed"),
        Some("tsc_unavailable"),
    ] {
        let mut cmd = qemu_command(image)?;
        cmd.args([
            "-accel",
            "tcg",
            "-display",
            "none",
            "-monitor",
            "none",
            "-nic",
            "none",
            "-smp",
            "2",
            "-snapshot",
            "-device",
            "isa-debug-exit,iobase=0xf4,iosize=0x04",
        ]);
        if reason != Some("not_authorized") {
            cmd.args(["-fw_cfg", "name=opt/anomalous/timebase,string=q35-hpet-v1"]);
        }
        match reason {
            Some("hpet_absent") => {
                cmd.args(["-machine", "hpet=off"]);
            }
            Some("mapping_failed") => {
                cmd.args(["-cpu", "qemu64,-pat"]);
            }
            Some("tsc_unavailable") => {
                cmd.args(["-cpu", "qemu64,-tsc"]);
            }
            _ => {}
        }
        run_qemu_with_transcript(cmd, smoke_timeout, |status, log| {
            verify_smoke_output(status, log, platform_required_events)?;
            verify_architecture(log, reason == Some("mapping_failed"))?;
            verify(log, reason)
        })
        .map_err(|error| format!("timebase {reason:?}: {error}"))?;
    }
    Ok(())
}

#[test]
fn exact_frequency_and_cleanup_are_mandatory() {
    let good = format!("{start}2400000000{end}");
    verify(&good, None).unwrap();
    for token in [
        "0",
        "99999999",
        "10000000000",
        "0500000000",
        "-1",
        "+100000000",
        "100000000.0",
    ] {
        assert!(verify(&format!("{start}{token}{end}"), None).is_err());
    }
    for invalid in [
        format!("{good}\n{good}"),
        good.replace("true", "false"),
        good.replace("pit", "tsc"),
    ] {
        assert!(verify(&invalid, None).is_err());
    }
    assert!(verify(&good, Some("hpet_absent")).is_err());
}
