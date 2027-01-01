//! Sole interrupt-masked BSP of the opt-in QEMU q35 diagnostic image.
use super::measurement::{self, registers, result};
use crate::arch::x86_64::{
    acpi,
    device_mapping::{device_region, map_device, unmap_device},
    interrupts,
    paging::{cache_policy, page_permissions, page_size},
    pci, platform_permit,
};
use core::{arch::asm, fmt::Write};

struct timer<'a>(&'a device_region);

impl registers for timer<'_> {
    fn read(&mut self, offset: usize) -> u32 {
        if offset > 0x154 || offset & 3 != 0 {
            return u32::MAX;
        }
        // SAFETY: This aligned dword is within the owned UC HPET page.
        unsafe { core::ptr::read_volatile((self.0.base() as usize + offset) as *const u32) }
    }

    fn enable(&mut self, enabled: bool) {
        // SAFETY: Only bit zero changes in the admitted, idle block.
        // Neither legacy replacement nor an interrupt source is enabled.
        unsafe {
            core::ptr::write_volatile((self.0.base() + 0x10) as *mut u32, u32::from(enabled));
        }
    }

    fn restore_counter(&mut self) {
        // SAFETY: The counter was initially zero and the disable has
        // been read back. The two halves are stable while frozen.
        unsafe {
            core::ptr::write_volatile((self.0.base() + 0xf0) as *mut u32, 0);
            core::ptr::write_volatile((self.0.base() + 0xf4) as *mut u32, 0);
        }
    }

    fn timestamp(&mut self) -> u64 {
        let (low, high): (u32, u32);
        // SAFETY: CPUID advertises TSC and SSE2. Keep the timestamp
        // between the UC samples, including at compiler level.
        unsafe {
            asm!("lfence", "rdtsc", "lfence", out("eax") low, out("edx") high,
                options(nostack, preserves_flags));
        }
        (u64::from(high) << 32) | u64::from(low)
    }
}

fn authorized() -> bool {
    if interrupts::interrupts_enabled() {
        return false;
    }
    let leaf = core::arch::x86_64::__cpuid(0x4000_0000);
    if [leaf.ebx, leaf.ecx, leaf.edx]
        != [
            u32::from_le_bytes(*b"TCGT"),
            u32::from_le_bytes(*b"CGTC"),
            u32::from_le_bytes(*b"GTCG"),
        ]
    {
        return false;
    }
    // SAFETY: The probe runs once outside PCI enumeration. The sole BSP
    // owns CF8 and fw_cfg while interrupts are masked. Restore CF8 even
    // if the host bridge does not match.
    unsafe {
        let saved: u32;
        asm!("in eax, dx", in("dx") 0xcf8u16, out("eax") saved, options(nostack, preserves_flags));
        let q35 = pci::read_config(pci::selector, 0) == 0x29c0_8086;
        asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") saved, options(nostack, preserves_flags));
        q35 && platform_permit::matches(b"opt/anomalous/timebase", b"q35-hpet-v1")
    }
}

fn run() -> result<u64> {
    if !authorized() {
        return Err("not_authorized");
    }
    let required = (1 << 4) | (1 << 26);
    if core::arch::x86_64::__cpuid(1).edx & required != required {
        return Err("tsc_unavailable");
    }
    let mut read = acpi::physical_reader();
    let anchor = acpi::find_anchor(&mut read).map_err(|_| "anchor")?;
    let mut hpet = None;
    let mut duplicate = false;
    let rejected = acpi::tables(&mut read, &anchor, |table| {
        if table.signature == *b"HPET" {
            duplicate |= hpet.replace(*table).is_some();
        }
    })
    .map_err(|_| "root")?;
    if rejected != 0 || duplicate {
        return Err("ambiguous_firmware");
    }
    let info = acpi::hpet(&mut read, &hpet.ok_or("hpet_absent")?).map_err(|_| "hpet_profile")?;
    if info.base != 0xfed0_0000 || info.number != 0 || info.block_id != measurement::block_id {
        return Err("hpet_profile");
    }
    let permissions = page_permissions {
        user: false,
        writable: true,
        executable: false,
        cache: cache_policy::uncached,
    };
    // SAFETY: Only the reviewed q35 block, after the read-only probe has
    // returned its mapping. No other owner can borrow this page here.
    let region =
        unsafe { map_device(info.base, page_size, permissions) }.map_err(|_| "mapping_failed")?;
    let outcome = measurement::exercise(&mut timer(&region));
    // SAFETY: No register reference escapes the operation above.
    if unsafe { unmap_device(region) }.is_err() {
        return Err(if outcome == Err("restore_failed") {
            "restore_and_unmap_failed"
        } else {
            "unmap_failed"
        });
    }
    outcome
}

pub(in crate::arch::x86_64) fn report_calibration(serial: &mut impl Write) {
    match run() {
        Ok(hz) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.tsc.calibrated","level":"info","reference_hz":100000000,"frequency_hz":{hz},"samples":3,"restored":true,"unmapped":true,"delivery":"pit"}}"#
            );
        }
        Err(reason) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.tsc.refused","level":"warn","reason":"{reason}","delivery":"pit"}}"#
            );
        }
    }
}
