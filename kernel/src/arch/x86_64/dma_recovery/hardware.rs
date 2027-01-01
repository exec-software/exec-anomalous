//! QEMU q35 256 MiB, one BSP, no hotplug. The boot controller is read only.
use super::{command, exercise, fis, idle, permit, receive_enable, registers, result};
use crate::arch::x86_64::{
    device_mapping::{device_region, map_device, unmap_device},
    dma::{dma_allocator, dma_window},
    interrupts,
    paging::{cache_policy, page_permissions, page_size},
    pci,
};
use core::{arch::asm, fmt::Write};

const proof: u32 = pci::selector | (5 << 11);
const onboard: u32 = pci::selector | (31 << 11) | (2 << 8);
const abar: u64 = 0xfebf_1000;
const storage_id: u32 = 0x2922_8086;

/// Observe only. No I/O authority follows from enumeration alone.
#[derive(Default)]
pub(in super::super) struct candidate {
    host: bool,
    secondary: bool,
    boot: bool,
    conflict: bool,
}

impl candidate {
    pub(in super::super) fn observe(&mut self, f: &pci::pci_function) {
        let bar = f.regions[5];
        let ich9 = (f.vendor, f.device, f.class) == (0x8086, 0x2922, 0x0106_0102)
            && f.sizing == pci::pci_sizing::measured
            && f.chain == pci::pci_chain::complete
            && !bar.wide
            && !bar.prefetchable
            && bar.length == page_size;
        match f.address {
            pci::selector => self.host = (f.vendor, f.device) == (0x8086, 0x29c0),
            proof => self.secondary = ich9 && f.header == 0 && bar.base == abar,
            onboard => self.boot = ich9 && bar.base == abar + page_size,
            _ => {}
        }
        for (index, region) in f.regions.iter().enumerate() {
            if f.address == proof && index == 5 {
                continue;
            }
            if region.base != 0
                && region.base < abar + page_size
                && region.base.saturating_add(region.length.max(1)) > abar
            {
                self.conflict = true;
            }
        }
    }

    pub(in super::super) fn report(self, serial: &mut impl Write, scan: pci::pci_scan) {
        match self.run(scan) {
            Ok(()) => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.dma.recovered","level":"info","address":{proof},"port":0,"frames":1,"running":true,"release_blocked":true,"quarantined":true,"stopped":true,"restored":true,"scrubbed":true,"accounting_restored":true,"unmapped":true}}"#
                );
            }
            Err(reason) => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"platform.dma.refused","level":"warn","reason":"{reason}"}}"#
                );
            }
        }
    }

    fn run(self, scan: pci::pci_scan) -> result<()> {
        if interrupts::interrupts_enabled() || !self.host {
            return Err("not_authorized");
        }
        // SAFETY: Sole BSP in the interrupt-masked platform report. Only
        // this opt-in image owns the firmware selector for this interval.
        if !unsafe { permit::present() } {
            return Err("not_authorized");
        }
        if !self.secondary {
            return Err("missing");
        }
        if !self.boot
            || self.conflict
            || scan.unstable != 0
            || scan.malformed_chains != 0
            || (scan.functions, scan.measured, scan.declined) != (6, 5, 1)
            || !identity()
        {
            return Err("controller_profile");
        }
        let permissions = page_permissions {
            user: false,
            writable: true,
            executable: false,
            cache: cache_policy::uncached,
        };
        // SAFETY: The reviewed QEMU layout has distinct restored BARs,
        // fixed selector 05.0, and a single same-root BSP for this operation.
        let region =
            unsafe { map_device(abar, page_size, permissions) }.map_err(|_| "mapping_failed")?;
        // Avoid a nested allocator borrow. The MMIO leaf already exists
        // before the lease begins and is retired even on terminal quarantine.
        let outcome = crate::memory::with_frame_allocator(|ledger| {
            let window =
                dma_window::new(0x10_0000, 0x0800_0000 - 0x10_0000).map_err(|_| "window_failed")?;
            // SAFETY: The q35 low RAM window is identity mapped WB. Only
            // free ledger frames are offered, on this one coherent BSP.
            let mut dma = unsafe { dma_allocator::new(ledger, window) };
            exercise(&mut port(&region), &mut dma)
        });
        // SAFETY: The callback has returned. No register reference escapes.
        let unmapped = unsafe { unmap_device(region) }.is_ok();
        super::finish_probe(outcome.unwrap_or(Err("allocator_busy")), unmapped)
    }
}

/// Recheck decode, existing bus master permission, BAR and the separate boot
/// function on each handoff. Never change the PCI command register.
fn identity() -> bool {
    // SAFETY: The enumerator relinquished CF8 on this BSP. Interrupts
    // remain masked. Save and restore the latch even on a mismatch.
    unsafe {
        let saved: u32;
        asm!("in eax, dx", in("dx") 0xcf8u16, out("eax") saved, options(nostack, preserves_flags));
        let valid = pci::read_config(proof, 0) == storage_id
            && pci::read_config(proof, 4) & 0xffff == 0x0107
            && pci::read_config(proof, 0x24) == abar as u32
            && pci::read_config(onboard, 0) == storage_id
            && pci::read_config(onboard, 0x24) == (abar + page_size) as u32;
        asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") saved, options(nostack, preserves_flags));
        valid
    }
}

struct port<'a>(&'a device_region);

impl registers for port<'_> {
    fn current(&mut self) -> bool {
        identity()
    }

    fn read(&mut self, offset: u32) -> u32 {
        if offset & 3 != 0 || u64::from(offset) + 4 > page_size {
            return u32::MAX;
        }
        // SAFETY: A checked aligned dword inside the borrowed UC ABAR.
        unsafe { core::ptr::read_volatile((self.0.base() + u64::from(offset)) as *const u32) }
    }

    fn set_fis(&mut self, base: u32) {
        // SAFETY: Only port zero's low address register. The verified upper
        // half is zero, FRE and FR are clear and the caller owns the address.
        unsafe { core::ptr::write_volatile((self.0.base() + u64::from(fis)) as *mut u32, base) }
    }

    fn enable_receive(&mut self, enable: bool) {
        let value = if enable { idle | receive_enable } else { idle };
        // SAFETY: Only FRE changes relative to the measured idle word.
        // Neither write can set ST, CLO, an interrupt or an engine reset.
        unsafe {
            core::ptr::write_volatile((self.0.base() + u64::from(command)) as *mut u32, value)
        }
    }
}
