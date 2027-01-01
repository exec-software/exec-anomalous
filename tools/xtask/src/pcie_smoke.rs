//! Protocol assertions for the existing q35 runner. Require every measured
//! endpoint exactly once, with neither a resize nor vector programming.
use super::platform_fixture::{self, *};

fn expected(fixture: platform_fixture) -> Vec<String> {
    let mut records = Vec::new();
    let endpoints: &[(u32, u32, u32, u32)] = if fixture == modern {
        &[(2, 0, 3, 1), (3, 0, 4, 1), (4, 0, 2, 1)]
    } else {
        &[(2, 2, 5, 3), (3, 0, 2, 1)]
    };
    for &(slot, headers, vectors, bar) in endpoints {
        let address = 0x8000_0000u32 | slot << 11;
        if fixture == no_pat {
            records.push(format!(r#"{{"schema":1,"event":"platform.pcie.refused","level":"warn","address":{address},"reason":"mapping_failed"}}"#));
        } else {
            records.push(format!(r#"{{"schema":1,"event":"platform.pcie.configuration","level":"info","address":{address},"headers":{headers},"resizable":0,"msix":true,"unmapped":true}}"#));
            records.push(format!(r#"{{"schema":1,"event":"platform.pcie.msix","level":"info","address":{address},"vectors":{vectors},"enabled":false,"masked":false,"table_bar":{bar},"pending_bar":{bar},"programmed":false}}"#));
        }
    }
    if fixture == modern {
        records.push(r#"{"schema":1,"event":"platform.pcie.configuration","level":"info","address":2147493888,"headers":0,"resizable":0,"msix":true,"unmapped":true}"#.into());
        records.push(r#"{"schema":1,"event":"platform.pcie.msix_refused","level":"warn","address":2147493888,"reason":"display_unmeasured"}"#.into());
    }
    records
}

pub(super) fn verify(transcript: &str, fixture: platform_fixture) -> Result<(), String> {
    let observed = transcript.lines().filter(|s| s.contains("platform.pcie."));
    if !observed.eq(expected(fixture)) {
        return Err(format!(
            "unexpected PCIe configuration or MSI-X resources for {fixture:?}"
        ));
    }
    Ok(())
}

#[test]
fn discovery_rejects_late_duplicate_or_programmed_vectors() {
    for fixture in [transitional, modern, no_pat, legacy_only, extra_disk] {
        let records = expected(fixture);
        let good = records.join("\n");
        verify(&good, fixture).unwrap();
        assert!(verify(&format!("{good}\n{}", records[0]), fixture).is_err());
        assert!(verify(&records[1..].join("\n"), fixture).is_err());
        if fixture != no_pat {
            assert!(verify(&good.replace("false", "true"), fixture).is_err());
        }
    }
}
