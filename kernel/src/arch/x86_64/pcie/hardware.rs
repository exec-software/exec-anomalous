use super::*;
use crate::arch::x86_64::device_mapping::{probe_error, probe_page};
use core::fmt::Write;

fn inspect_page(
    f: &pci::pci_function,
    space: Option<&acpi::configuration_space>,
) -> result<observation> {
    let configuration = || {
        let host = pci::read_config(pci::selector, 0);
        let decode = u64::from(pci::read_config(pci::selector, 0x60))
            | u64::from(pci::read_config(pci::selector, 0x64)) << 32;
        page(space.ok_or("mcfg")?, f.address, host, decode)
    };
    let base = configuration()?;
    // SAFETY: Bus-zero ECAM for the one checked q35 aperture. One aligned,
    // read-only UC page is borrowed during the exclusive masked BSP scan.
    let snapshot =
        unsafe { probe_page(base, |read| inspect(f, read)) }.map_err(|e| match e {
            probe_error::mapping_failed => "mapping_failed",
            probe_error::unmap_failed => "unmap_failed",
        })??;
    if configuration()? != base
        || pci::read_config(f.address, 4) as u16 != snapshot.command
        || pci::read_config(f.address, 0x2c) != snapshot.subsystem
        || pci::read_config(f.address, 0) != (u32::from(f.device) << 16 | u32::from(f.vendor))
    {
        return Err("unstable");
    }
    Ok(snapshot)
}

pub(in super::super) fn report(
    serial: &mut impl Write,
    f: &pci::pci_function,
    space: Option<&acpi::configuration_space>,
) {
    if f.capability(0x10).is_none() && f.capability(0x11).is_none() {
        return;
    }
    let address = f.address;
    let state = match inspect_page(f, space) {
        Ok(s) => s,
        Err(reason) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.pcie.refused","level":"warn","address":{address},"reason":"{reason}"}}"#
            );
            return;
        }
    };
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.pcie.configuration","level":"info","address":{address},"headers":{},"resizable":{},"msix":{},"unmapped":true}}"#,
        state.headers,
        state.apertures.iter().flatten().count(),
        state.msix.is_some() || state.msix_unmeasured
    );
    for (index, item) in state.apertures.iter().enumerate() {
        if let Some(a) = item {
            let r = f.regions[index];
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.pcie.rebar","level":"info","address":{address},"index":{index},"supported_sizes":{},"programmed_encoding":{},"wide":{},"prefetchable":{},"measured_bytes":{}}}"#,
                a.supported_sizes, a.programmed_encoding, r.wide, r.prefetchable, r.length
            );
        }
    }
    if state.msix_unmeasured {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"platform.pcie.msix_refused","level":"warn","address":{address},"reason":"display_unmeasured"}}"#
        );
    }
    if let Some(v) = state.msix {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"platform.pcie.msix","level":"info","address":{address},"vectors":{},"enabled":{},"masked":{},"table_bar":{},"pending_bar":{},"programmed":false}}"#,
            v.count,
            v.enabled,
            v.masked,
            v.table & 7,
            v.pending & 7
        );
    }
}
