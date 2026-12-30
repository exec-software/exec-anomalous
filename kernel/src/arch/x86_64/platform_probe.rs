//! A read-only platform report: run ACPI discovery and PCI enumeration once
//! and write what they found as structured events.
//!
//! This is the boot-path consumer that [ADR 0390](../../../../docs/adr/0390-enumerate-pci-devices-and-size-their-regions.md)
//! and [ADR 0391](../../../../docs/adr/0391-discover-platform-topology-from-acpi.md)
//! both lack, and the only way either mechanism is exercised against real
//! firmware. It is a diagnostic, not a driver: it enables nothing, routes
//! nothing and retains nothing. The report goes to the serial console and the
//! boot continues exactly as it would have.
//!
//! It runs behind its own feature so the normal image carries none of it. PCI
//! sizing writes configuration state, which no ordinary boot should do.

use core::fmt::Write;

use super::acpi;
use super::pci;

/// Virtio's vendor-specific PCI capability, the one that matters for ADR 0395.
const capability_vendor_specific: u8 = 0x09;
const capability_msi: u8 = 0x05;
const capability_msi_x: u8 = 0x11;
const capability_express: u8 = 0x10;

fn report_acpi(serial: &mut impl Write) {
    let mut read = acpi::physical_reader();
    let anchor = match acpi::find_anchor(&mut read) {
        Ok(anchor) => anchor,
        Err(error) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.acpi.absent","level":"warn","reason":"{}"}}"#,
                reason(error)
            );
            return;
        }
    };
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.acpi.anchor","level":"info","revision":{},"root":{},"extended":{}}}"#,
        anchor.revision, anchor.root, anchor.extended
    );

    // One pass to count and name the tables, then targeted passes for the two
    // this record interprets. Re-reading is cheaper than retaining a list.
    let mut count = 0u16;
    let mut madt = None;
    let mut mcfg = None;
    let rejected = acpi::tables(&mut read, &anchor, |table| {
        count = count.saturating_add(1);
        if table.signature == *b"APIC" {
            madt = Some(*table);
        } else if table.signature == *b"MCFG" {
            mcfg = Some(*table);
        }
    });
    match rejected {
        Ok(rejected) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.acpi.tables","level":"info","accepted":{count},"rejected":{rejected}}}"#
            );
        }
        Err(error) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.acpi.root_failed","level":"warn","reason":"{}"}}"#,
                reason(error)
            );
            return;
        }
    }

    if let Some(table) = madt {
        match acpi::interrupt_topology(&mut read, &table) {
            Ok(found) => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.acpi.interrupts","level":"info","local_apic":{},"processors":{},"ioapics":{},"overrides":{},"legacy_pic":{},"truncated":{}}}"#,
                    found.local_apic_address,
                    found.local_apics,
                    found.ioapic_count,
                    found.override_count,
                    found.legacy_pic_present,
                    found.truncated
                );
                for entry in &found.ioapics[..usize::from(found.ioapic_count)] {
                    let _ = writeln!(
                        serial,
                        r#"{{"schema":1,"event":"platform.acpi.ioapic","level":"info","id":{},"address":{},"interrupt_base":{}}}"#,
                        entry.id, entry.address, entry.interrupt_base
                    );
                }
                // The two legacy lines the kernel currently delivers on.
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.acpi.legacy_routing","level":"info","timer":{},"keyboard":{}}}"#,
                    found.resolve(0),
                    found.resolve(1)
                );
            }
            Err(error) => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.acpi.madt_failed","level":"warn","reason":"{}"}}"#,
                    reason(error)
                );
            }
        }
    }

    if let Some(table) = mcfg {
        match acpi::configuration_space(&mut read, &table) {
            Ok(found) => {
                for entry in &found.allocations[..usize::from(found.count)] {
                    let _ = writeln!(
                        serial,
                        r#"{{"schema":1,"event":"platform.acpi.configuration","level":"info","base":{},"segment":{},"start_bus":{},"end_bus":{},"length":{}}}"#,
                        entry.base,
                        entry.segment,
                        entry.start_bus,
                        entry.end_bus,
                        entry.length()
                    );
                }
            }
            Err(error) => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.acpi.mcfg_failed","level":"warn","reason":"{}"}}"#,
                    reason(error)
                );
            }
        }
    }
}

fn reason(error: acpi::acpi_error) -> &'static str {
    match error {
        acpi::acpi_error::anchor_absent => "anchor_absent",
        acpi::acpi_error::unreadable => "unreadable",
        acpi::acpi_error::checksum => "checksum",
        acpi::acpi_error::malformed => "malformed",
    }
}

fn report_pci(serial: &mut impl Write) {
    let scan = pci::scan(|function| {
        let sized = function.sizing == pci::pci_sizing::measured;
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"platform.pci.function","level":"info","address":{},"vendor":{},"device":{},"class":{},"header":{},"sized":{},"capabilities":{},"chain":"{}"}}"#,
            function.address,
            function.vendor,
            function.device,
            function.class_code(),
            function.header,
            sized,
            function.capability_count,
            match function.chain {
                pci::pci_chain::complete => "complete",
                pci::pci_chain::absent => "absent",
                pci::pci_chain::malformed => "malformed",
            }
        );
        for (index, region) in function.regions.iter().enumerate() {
            // A declined function reports bases with no length; report those
            // too, or a display adapter looks like it has no regions at all.
            if !region.present() && region.base == 0 {
                continue;
            }
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.pci.region","level":"info","address":{},"index":{index},"base":{},"length":{},"wide":{},"prefetchable":{}}}"#,
                function.address, region.base, region.length, region.wide, region.prefetchable
            );
        }
        // Naming the capabilities later records depend on makes a virtio
        // device visible in the transcript without interpreting it here.
        for id in [
            capability_vendor_specific,
            capability_msi,
            capability_msi_x,
            capability_express,
        ] {
            if let Some(entry) = function.capability(id) {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.pci.capability","level":"info","address":{},"id":{},"offset":{}}}"#,
                    function.address, entry.id, entry.offset
                );
            }
        }
    });
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.pci.scan","level":"info","functions":{},"measured":{},"declined":{},"malformed_chains":{},"unstable":{}}}"#,
        scan.functions, scan.measured, scan.declined, scan.malformed_chains, scan.unstable
    );
}

/// Write the whole platform report. Runs with external interrupts disabled,
/// because both mechanisms require exclusive use of the configuration selector
/// and read firmware memory on the bootstrap tables.
pub fn report(serial: &mut impl Write) {
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.probe.begin","level":"info","acpi":true,"pci":true}}"#
    );
    let ran = super::with_external_interrupts_disabled(|| {
        report_acpi(serial);
        report_pci(serial);
    });
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.probe.end","level":"info","completed":{}}}"#,
        ran.is_some()
    );
}
