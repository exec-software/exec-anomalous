//! A read-only platform report: run ACPI discovery and PCI enumeration once
//! and write what they found as structured events.
//!
//! The diagnostic reads firmware tables and device metadata. The temporary
//! AHCI mapping is removed before reporting (ADR 0397). No device is
//! activated by discovery and no interrupt route changes. The distinct
//! dma_recovery_test image can exercise an explicitly granted secondary
//! controller with no media or a disposable disk (ADRs 0400 and 0401).
//!
//! It runs behind its own feature so the normal image carries none of it. PCI
//! sizing writes configuration state, which no ordinary boot should do.
//!
//! Virtio discovery checks the modern PCI structures against measured BARs.
//! Discovery does not map those BARs or program queues.

use core::fmt::Write;

use super::acpi;
use super::apic;
use super::pci;
use super::virtio::{self, virtio_kind};

/// Virtio's vendor-specific PCI capability, the one that matters for ADR 0395.
const capability_vendor_specific: u8 = 0x09;
const capability_msi: u8 = 0x05;
const capability_msi_x: u8 = 0x11;
const capability_express: u8 = 0x10;

fn report_acpi(serial: &mut impl Write) -> Option<acpi::configuration_space> {
    let mut read = acpi::physical_reader();
    let anchor = match acpi::find_anchor(&mut read) {
        Ok(anchor) => anchor,
        Err(error) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.acpi.absent","level":"warn","reason":"{}"}}"#,
                reason(error)
            );
            return None;
        }
    };
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.acpi.anchor","level":"info","revision":{},"root":{},"extended":{}}}"#,
        anchor.revision, anchor.root, anchor.extended
    );

    // Keep only the headers needed for the report. The single-block q35
    // profile declines ambiguous timer descriptions before touching MMIO.
    let mut count = 0u16;
    let mut madt = None;
    let mut mcfg = None;
    let mut duplicate_mcfg = false;
    let mut configuration = None;
    let mut hpet = None;
    let mut duplicate_hpet = false;
    let rejected = acpi::tables(&mut read, &anchor, |table| {
        count = count.saturating_add(1);
        if table.signature == *b"APIC" {
            madt = Some(*table);
        } else if table.signature == *b"MCFG" {
            duplicate_mcfg |= mcfg.replace(*table).is_some();
        } else if table.signature == *b"HPET" {
            duplicate_hpet |= hpet.replace(*table).is_some();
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
            return None;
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
                if !duplicate_mcfg && rejected == Ok(0) {
                    configuration = Some(found);
                }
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
    if duplicate_hpet {
        report_hpet_refusal(serial, "ambiguous_table");
    } else if let Some(table) = hpet {
        match acpi::hpet(&mut read, &table) {
            Ok(info) => report_hpet(serial, info),
            Err(error) => report_hpet_refusal(serial, reason(error)),
        }
    } else {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"platform.hpet.absent","level":"info"}}"#
        );
    }
    configuration
}

fn report_hpet_refusal(serial: &mut impl Write, reason: &str) {
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.hpet.refused","level":"warn","reason":"{reason}"}}"#
    );
}

fn report_hpet(serial: &mut impl Write, info: acpi::hpet_info) {
    use super::device_mapping::{probe_error, probe_page};

    // A checksummed table is still input. Admit only the q35 timer block.
    if info.base != 0xfed0_0000 || info.number != 0 {
        return report_hpet_refusal(serial, "timer_profile");
    }
    // SAFETY: This probe runs once under the bootstrap interrupt guard.
    // Both dwords of the q35 General Capabilities and ID register are
    // read-only and constant. Neither the counter nor configuration is used.
    let observed = unsafe { probe_page(info.base, |read| (read(0), read(4))) };
    let period_fs = match observed {
        Ok((Some(id), Some(period))) if id == info.block_id && id & 0xff != 0 => period,
        Ok(_) => return report_hpet_refusal(serial, "identity"),
        Err(probe_error::mapping_failed) => return report_hpet_refusal(serial, "mapping_failed"),
        Err(probe_error::unmap_failed) => return report_hpet_refusal(serial, "unmap_failed"),
    };
    let Some(frequency_hz) = super::clock::hpet_frequency(period_fs) else {
        return report_hpet_refusal(serial, "period");
    };
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.hpet.capabilities","level":"info","base":{},"block_id":{},"period_fs":{period_fs},"frequency_hz":{frequency_hz},"unmapped":true}}"#,
        info.base, info.block_id
    );
}

fn reason(error: acpi::acpi_error) -> &'static str {
    match error {
        acpi::acpi_error::anchor_absent => "anchor_absent",
        acpi::acpi_error::unreadable => "unreadable",
        acpi::acpi_error::checksum => "checksum",
        acpi::acpi_error::malformed => "malformed",
    }
}

fn apic_reason(error: apic::apic_error) -> &'static str {
    match error {
        apic::apic_error::unreachable => "unreachable",
        apic::apic_error::identity_mismatch => "identity_mismatch",
        apic::apic_error::unsupported => "unsupported",
    }
}

/// Report the APIC register files and the routing this record would compute.
///
/// This reads and writes nothing: the local APIC is not enabled, no redirection
/// entry is written, and the 8259 pair is left exactly as it is. It exists so
/// the register logic is exercised against real firmware before the routing is
/// turned on, which is the qualification ADR 0390 and 0391 both had to go
/// through.
fn report_apic(serial: &mut impl Write) {
    let mut read = acpi::physical_reader();
    let Ok(anchor) = acpi::find_anchor(&mut read) else {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"platform.apic.absent","level":"warn","reason":"no_anchor"}}"#
        );
        return;
    };

    let mut madt = None;
    let walked = acpi::tables(&mut read, &anchor, |table| {
        if table.signature == *b"APIC" {
            madt = Some(*table);
        }
    });
    if walked.is_err() {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"platform.apic.root_failed","level":"warn","reason":"{}"}}"#,
            reason(walked.expect_err("checked above"))
        );
        return;
    }
    let Some(table) = madt else {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"platform.apic.no_madt","level":"warn"}}"#
        );
        return;
    };
    let Ok(found) = acpi::interrupt_topology(&mut read, &table) else {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"platform.apic.madt_failed","level":"warn"}}"#
        );
        return;
    };

    // The local APIC's identity is read before anything would be enabled,
    // because its state at boot is not specified.
    match apic::read_local_apic_hardware(found.local_apic_address) {
        Some(identity) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.apic.local","level":"info","id":{},"version":{},"base":{}}}"#,
                identity.id, identity.version, found.local_apic_address
            );
        }
        None => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.apic.local_unreachable","level":"warn","base":{}}}"#,
                found.local_apic_address
            );
        }
    }

    for described in &found.ioapics[..usize::from(found.ioapic_count)] {
        match apic::read_ioapic_identity_hardware(u64::from(described.address), described) {
            Ok(identity) => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.apic.ioapic_identity","level":"info","id":{},"version":{},"global_base":{},"base":{}}}"#,
                    described.id,
                    identity.version,
                    identity.global_interrupt_base,
                    described.address
                );
            }
            Err(error) => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.apic.ioapic_refused","level":"warn","id":{},"reason":"{}"}}"#,
                    described.id,
                    apic_reason(error)
                );
            }
        }
    }

    // The routing as computed, which is what a later record would write. It is
    // reported rather than applied: the 8259 pair stays as it is.
    for entry in apic::computed_routing(&found) {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"platform.apic.redirection","level":"info","interrupt":{},"vector":{},"mode":"{}","masked":{}}}"#,
            entry.interrupt,
            entry.vector,
            match entry.mode {
                apic::delivery_mode::edge => "edge",
                apic::delivery_mode::level => "level",
            },
            entry.masked
        );
    }
}

/// Report PCI functions and discover virtio devices in a single PCI scan.
///
/// Driver activation requires a separate owner that can negotiate features,
/// retain DMA grants and reset the device. This report does none of those.
fn report_pci(serial: &mut impl Write, space: Option<&acpi::configuration_space>) {
    let mut found_block: u16 = 0;
    let mut found_net: u16 = 0;
    let mut discovered: u32 = 0;
    let mut failed: u32 = 0;

    #[cfg(feature = "dma_recovery_test")]
    let mut candidate = super::dma_recovery::candidate::default();
    let scan = pci::scan(|function| {
        #[cfg(feature = "dma_recovery_test")]
        candidate.observe(function);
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

        super::pcie::report(serial, function, space);
        if let Some(result) = super::ahci::probe(function) {
            match result {
                Ok(ports) => {
                    let _ = writeln!(
                        serial,
                        r#"{{"schema":1,"event":"platform.ahci.ports","level":"info","address":{},"version":{},"implemented":{},"linked":{},"empty":{},"unmapped":true}}"#,
                        function.address,
                        ports.version,
                        ports.implemented,
                        ports.linked,
                        ports.empty
                    );
                }
                Err(reason) => {
                    let _ = writeln!(
                        serial,
                        r#"{{"schema":1,"event":"platform.ahci.refused","level":"warn","address":{},"reason":"{reason:?}"}}"#,
                        function.address
                    );
                }
            }
            return;
        }

        let Some(kind) = virtio_kind::identify(function.vendor, function.device) else {
            return;
        };
        // A transitional ID can have a modern interface or be legacy-only.
        // Never infer a usable transport from the ID alone.
        match virtio::parse_common_config(function, |offset| {
            pci::read_config(function.address, offset)
        }) {
            Ok(config) => {
                discovered += 1;
                if kind == virtio_kind::block {
                    found_block = found_block.saturating_add(1);
                }
                if kind == virtio_kind::network {
                    found_net = found_net.saturating_add(1);
                }
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.virtio.device","level":"info","address":{},"device_id":"0x{:04x}","kind":"{}","transport":"modern","common_bar":{},"notify_bar":{},"notify_multiplier":{},"device_config":{},"mapped":false,"initialized":false}}"#,
                    function.address,
                    function.device,
                    kind.name(),
                    config.common.bar,
                    config.notify.bar,
                    config.notify_offset_multiplier,
                    config.device.is_some()
                );
            }
            Err(error) => {
                failed += 1;
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.virtio.failed","level":"warn","address":{},"device_id":"0x{:04x}","kind":"{}","reason":"{}"}}"#,
                    function.address,
                    function.device,
                    kind.name(),
                    error.reason()
                );
            }
        }
    });
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.pci.scan","level":"info","functions":{},"measured":{},"declined":{},"malformed_chains":{},"unstable":{}}}"#,
        scan.functions, scan.measured, scan.declined, scan.malformed_chains, scan.unstable
    );
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.virtio.summary","level":"info","functions":{},"block":{},"network":{},"discovered":{},"mapped":0,"failed":{}}}"#,
        scan.functions, found_block, found_net, discovered, failed
    );
    #[cfg(feature = "dma_recovery_test")]
    candidate.report(serial, scan);
}

/// Write the whole platform report. Runs with external interrupts disabled,
/// because both mechanisms require exclusive use of the configuration selector
/// and read firmware memory on the bootstrap tables.
pub fn report(serial: &mut impl Write) {
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.probe.begin","level":"info","acpi":true,"pci":true,"apic":true,"virtio":true,"ahci":true}}"#
    );
    let ran = super::with_external_interrupts_disabled(|| {
        let space = report_acpi(serial);
        report_pci(serial, space.as_ref());
        report_apic(serial);
    });
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.probe.end","level":"info","completed":{}}}"#,
        ran.is_some()
    );
}
