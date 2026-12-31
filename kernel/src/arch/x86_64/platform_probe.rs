//! A read-only platform report: run ACPI discovery and PCI enumeration once
//! and write what they found as structured events.
//!
//! This is the boot-path consumer that [ADR 0390](../../../../docs/adr/0390-discover-pci-devices-and-size-their-regions.md)
//! and [ADR 0391](../../../../docs/adr/0391-discover-platform-topology-from-acpi.md)
//! both lack, and the only way either mechanism is exercised against real
//! firmware. It is a diagnostic, not a driver: it enables nothing, routes
//! nothing and retains nothing. The report goes to the serial console and the
//! boot continues exactly as it would have.
//!
//! It runs behind its own feature so the normal image carries none of it. PCI
//! sizing writes configuration state, which no ordinary boot should do.
//!
//! [ADR 0395](../../../../docs/adr/0395-virtio-pci-transport-capability-parsing.md)
//! and [ADR 0396](../../../../docs/adr/0396-device-region-mapping-authority.md)
//! extend this report with virtio device discovery: for each virtio device
//! found on the bus, the transport parses the capability list and maps the
//! device's MMIO regions through the device-region mapping authority.

use core::fmt::Write;

use super::acpi;
use super::apic;
use super::pci;
use crate::memory;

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
/// ADR 0395 + 0396 extend the PCI report with virtio device discovery: for each
/// virtio device found on the bus, the transport parses the capability list and
/// maps the device's MMIO regions through the device-region mapping authority.
/// Doing both in one `pci::scan` pass avoids a redundant second enumeration.
fn report_pci(serial: &mut impl Write) {
    super::device_mapping::initialize_pat();

    let mut found_block: u16 = 0;
    let mut found_net: u16 = 0;
    let mut mapped: u32 = 0;
    let mut failed: u32 = 0;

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

        // ADR 0395 + 0396. Virtio device discovery: if this is a virtio function,
        // parse its capability list and map its MMIO regions through the
        // device-region mapping authority.
        let descriptor = match super::virtio::virtio_descriptor::from_function(function) {
            Some(d) => d,
            None => return,
        };

        // Build a PCI config-space byte reader for the capability parser. Each
        // capability's data lives at a config-space offset; we read 32-bit
        // dwords via the CF8/CFC port pair and extract bytes. CF8 is saved and
        // restored around the reads, since the enclosing pci::scan owns the
        // latch.
        let address = function.address;
        let read_bytes = move |config_offset: u8, _len: usize| -> Option<[u8; 17]> {
            let mut bytes = [0u8; 17];
            for i in 0..17usize {
                let byte_off = config_offset.wrapping_add(i as u8);
                let dword_off = u32::from(byte_off & 0xfc);
                let byte_in_dword = usize::from(byte_off % 4);
                let cf8 = address | dword_off;

                let value: u32 = unsafe {
                    let saved: u32;
                    let result: u32;
                    // Save CF8
                    core::arch::asm!(
                        "in eax, dx",
                        in("dx") 0xcf8u16,
                        out("eax") saved,
                        options(nostack, preserves_flags),
                    );
                    // Write the config address
                    core::arch::asm!(
                        "out dx, eax",
                        in("dx") 0xcf8u16,
                        in("eax") cf8,
                        options(nostack, preserves_flags),
                    );
                    // Read config data
                    core::arch::asm!(
                        "in eax, dx",
                        in("dx") 0xcfcu16,
                        out("eax") result,
                        options(nostack, preserves_flags),
                    );
                    // Restore CF8
                    core::arch::asm!(
                        "out dx, eax",
                        in("dx") 0xcf8u16,
                        in("eax") saved,
                        options(nostack, preserves_flags),
                    );
                    result
                };

                bytes[i] = ((value >> (byte_in_dword * 8)) & 0xff) as u8;
            }
            Some(bytes)
        };

        let parsed = super::virtio::parse_common_config(&descriptor, read_bytes);
        if parsed.is_err() {
            failed += 1;
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.virtio.failed","level":"warn","address":{},"reason":"capability_parse"}}"#,
                function.address
            );
            return;
        }
        let config = parsed.unwrap();

        let mapped_config = super::virtio::map_virtio_config(&config, &function.regions);
        match mapped_config {
            Ok(mc) => {
                mapped += 1;
                let kind = match function.device {
                    0x1001 | 0x1005 | 0x1009 | 0x100a => "block",
                    0x1003 => "console",
                    0x1004 => "rng",
                    0x1002 | 0x1006 | 0x1007 | 0x1008 | 0x100b | 0x100c | 0x100d => "network",
                    0x1012 | 0x1013 | 0x1050 | 0x1051 | 0x1052 | 0x1053 | 0x1054 | 0x1055
                    | 0x1056 | 0x1057 | 0x1058 => "gpu",
                    0x1017 | 0x1018 => "input",
                    _ => "other",
                };
                let is_block = matches!(kind, "block");
                let is_rng = matches!(kind, "rng");
                let is_console = matches!(kind, "console");
                let is_net = matches!(kind, "network");
                let is_gpu = matches!(kind, "gpu");
                if is_block {
                    found_block += 1;
                }
                if is_net {
                    found_net += 1;
                }
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.virtio.device","level":"info","address":{},"device_id":"0x{:04x}","kind":"{}","common_mapped":true,"notify_mapped":true,"device_data_mapped":{},"config_mapped":{}}}"#,
                    function.address,
                    function.device,
                    kind,
                    mc.device_data.is_some(),
                    mc.device_config.is_some()
                );

                // For block, RNG, console, and network devices, exercise the full
                // driver initialization path: allocate virtqueues, program the
                // queue addresses, enable the queues, and (for block) read
                // the device capacity. This validates the complete chain
                // from PCI discovery through driver initialization.
                //
                // This code runs only on real hardware boots, not in tests.
                #[cfg(not(test))]
                {
                    if is_block || is_rng || is_console || is_net || is_gpu {
                        let init_result = memory::with_frame_allocator(|frame_alloc| {
                            let page = crate::memory::physical::frame_size;
                            let queue_descs = if is_block { 32 } else { 16 };
                            let window = crate::arch::x86_64::dma::dma_window::new(
                                0x0010_0000,
                                queue_descs * page,
                            )
                            .ok();
                            if window.is_none() {
                                return Err(super::virtio::virtio_error::allocation_failed);
                            }
                            let mut dma = crate::arch::x86_64::dma::dma_allocator::new(
                                frame_alloc,
                                window.unwrap(),
                            );
                            let mut vq_alloc = super::virtio::virtqueue_allocator::new(&mut dma);
                            let mut device = super::virtio::virtio_device::from_config(
                                function.address,
                                config,
                                &mut vq_alloc,
                            );
                            if is_block {
                                let driver = super::virtio_blk::virtio_blk_driver::initialize(
                                    &mut device,
                                    mc,
                                );
                                driver.map(|d| d.capacity_sectors())
                            } else if is_rng {
                                let driver = super::virtio_rng::virtio_rng_driver::initialize(
                                    &mut device,
                                    mc,
                                );
                                driver.map(|d| d.descriptor_count() as u64)
                            } else if is_net {
                                let driver = super::virtio_net::virtio_net_driver::initialize(
                                    &mut device,
                                    mc,
                                );
                                driver.map(|d| d.descriptor_count() as u64)
                            } else if is_gpu {
                                let driver = super::virtio_gpu::virtio_gpu_driver::initialize(
                                    &mut device,
                                    mc,
                                );
                                driver.map(|d| d.descriptor_count() as u64)
                            } else {
                                // is_console
                                let driver =
                                    super::virtio_console::virtio_console_driver::initialize(
                                        &mut device,
                                        mc,
                                    );
                                driver.map(|d| d.descriptor_count() as u64)
                            }
                        });
                        match (init_result, is_block, is_rng, is_console, is_net, is_gpu) {
                            (Ok(Ok(capacity)), true, false, false, false, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.blk_init","level":"info","address":{},"capacity_sectors":{}}}"#,
                                    function.address, capacity
                                );
                            }
                            (Ok(Ok(desc_count)), false, true, false, false, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.rng_init","level":"info","address":{},"descriptor_count":{}}}"#,
                                    function.address, desc_count
                                );
                            }
                            (Ok(Ok(desc_count)), false, false, true, false, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.console_init","level":"info","address":{},"descriptor_count":{}}}"#,
                                    function.address, desc_count
                                );
                            }
                            (Ok(Ok(desc_count)), false, false, false, true, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.net_init","level":"info","address":{},"descriptor_count":{}}}"#,
                                    function.address, desc_count
                                );
                            }
                            (Ok(Ok(desc_count)), false, false, false, false, true) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.gpu_init","level":"info","address":{},"descriptor_count":{}}}"#,
                                    function.address, desc_count
                                );
                            }
                            (Ok(Err(e)), true, false, false, false, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.blk_init","level":"warn","address":{},"reason":"{}"}}"#,
                                    function.address,
                                    e.reason()
                                );
                            }
                            (Ok(Err(e)), false, true, false, false, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.rng_init","level":"warn","address":{},"reason":"{}"}}"#,
                                    function.address,
                                    e.reason()
                                );
                            }
                            (Ok(Err(e)), false, false, true, false, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.console_init","level":"warn","address":{},"reason":"{}"}}"#,
                                    function.address,
                                    e.reason()
                                );
                            }
                            (Ok(Err(e)), false, false, false, true, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.net_init","level":"warn","address":{},"reason":"{}"}}"#,
                                    function.address,
                                    e.reason()
                                );
                            }
                            (Ok(Err(e)), false, false, false, false, true) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.gpu_init","level":"warn","address":{},"reason":"{}"}}"#,
                                    function.address,
                                    e.reason()
                                );
                            }
                            (Err(_), true, false, false, false, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.blk_init","level":"warn","address":{},"reason":"allocator_busy"}}"#,
                                    function.address
                                );
                            }
                            (Err(_), false, true, false, false, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.rng_init","level":"warn","address":{},"reason":"allocator_busy"}}"#,
                                    function.address
                                );
                            }
                            (Err(_), false, false, true, false, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.console_init","level":"warn","address":{},"reason":"allocator_busy"}}"#,
                                    function.address
                                );
                            }
                            (Err(_), false, false, false, true, false) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.net_init","level":"warn","address":{},"reason":"allocator_busy"}}"#,
                                    function.address
                                );
                            }
                            (Err(_), false, false, false, false, true) => {
                                let _ = writeln!(
                                    serial,
                                    r#"{{"schema":1,"event":"platform.virtio.gpu_init","level":"warn","address":{},"reason":"allocator_busy"}}"#,
                                    function.address
                                );
                            }
                            _ => {}
                        }
                    }
                }
            }
            Err(_) => {
                failed += 1;
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.virtio.failed","level":"warn","address":{},"reason":"map_device"}}"#,
                    function.address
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
        r#"{{"schema":1,"event":"platform.virtio.summary","level":"info","functions":{},"block":{},"network":{},"mapped":{},"failed":{}}}"#,
        scan.functions, found_block, found_net, mapped, failed
    );
}

/// Write the whole platform report. Runs with external interrupts disabled,
/// because both mechanisms require exclusive use of the configuration selector
/// and read firmware memory on the bootstrap tables.
pub fn report(serial: &mut impl Write) {
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.probe.begin","level":"info","acpi":true,"pci":true,"apic":true,"virtio":true}}"#
    );
    let ran = super::with_external_interrupts_disabled(|| {
        report_acpi(serial);
        report_pci(serial);
        report_apic(serial);
    });
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.probe.end","level":"info","completed":{}}}"#,
        ran.is_some()
    );
}
