//! Opt-in fixed calendar fixtures. The host's wall clock is not consulted.
use super::*;

fn verify(log: &str, expected: Option<[u32; 5]>) -> Result<(), String> {
    let mut rows = log.lines().filter(|s| s.contains("platform.rtc."));
    let row = rows.next().ok_or("missing RTC sample")?;
    if rows.next().is_some()
        || ["platform.routing.", "platform.tsc.", "platform.dma."]
            .iter()
            .any(|key| log.contains(key))
    {
        return Err("unexpected RTC image activity".into());
    }
    if let Some([year, month, day, hour, minute]) = expected {
        for second in 0..60 {
            if row
                == format!(
                    r#"{{"schema":1,"event":"platform.rtc.sampled","level":"info","year":{year},"month":{month},"day":{day},"hour":{hour},"minute":{minute},"second":{second},"binary":false,"hour24":true,"battery_valid":true,"stable":true,"nmi_mask_requested":true}}"#
                )
            {
                return Ok(());
            }
        }
    } else if row
        == r#"{"schema":1,"event":"platform.rtc.refused","level":"warn","reason":"not_authorized"}"#
    {
        return Ok(());
    }
    Err("unexpected RTC date, sampling mode or refusal".into())
}

pub(super) fn run(image: &Path) -> Result<(), String> {
    for (base, expected) in [
        ("2024-02-29T12:34:00", Some([2024, 2, 29, 12, 34])),
        ("2100-03-01T00:00:00", Some([2100, 3, 1, 0, 0])),
        ("2024-02-29T12:34:00", None),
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
            "-rtc",
            &format!("base={base},clock=vm"),
        ]);
        if expected.is_some() {
            cmd.args(["-fw_cfg", "name=opt/anomalous/rtc,string=q35-rtc-v1"]);
        }
        run_qemu_with_transcript(cmd, smoke_timeout, |status, log| {
            verify_smoke_output(status, log, platform_required_events)?;
            verify_architecture(log, false)?;
            verify(log, expected)
        })
        .map_err(|reason| format!("RTC boot {base}: {reason}"))?;
    }
    Ok(())
}

#[test]
fn stable_battery_backed_dates_are_required_once() {
    let row = r#"{"schema":1,"event":"platform.rtc.sampled","level":"info","year":2100,"month":3,"day":1,"hour":0,"minute":0,"second":59,"binary":false,"hour24":true,"battery_valid":true,"stable":true,"nmi_mask_requested":true}"#;
    let date = Some([2100, 3, 1, 0, 0]);
    verify(row, date).unwrap();
    for different in [
        row.replace("2100", "2000"),
        row.replace("59", "60"),
        row.replace("true", "false"),
        format!("{row}\n{row}"),
    ] {
        assert!(verify(&different, date).is_err());
    }
    assert!(verify(row, None).is_err());
}
