//! Exclusive q35 BSP. A selector claim never spans another device user.
use super::*;
use crate::arch::x86_64::{
    acpi,
    device_mapping::{device_region, map_device, unmap_device},
    interrupts,
    paging::{cache_policy, page_permissions, page_size},
};

struct mmio<'a>(&'a device_region);
impl registers for mmio<'_> {
    fn read(&self, offset: usize) -> u32 {
        assert!(offset < 4096 && offset & 3 == 0);
        // SAFETY: A checked dword in the borrowed controller page.
        unsafe { core::ptr::read_volatile((self.0.base() as usize + offset) as *const u32) }
    }
    fn write(&self, offset: usize, value: u32) {
        assert!(offset < 4096 && offset & 3 == 0);
        // SAFETY: Only the single BSP owns this UC register window.
        unsafe { core::ptr::write_volatile((self.0.base() as usize + offset) as *mut u32, value) }
    }
}

fn topology() -> result<interrupt_topology> {
    let mut read = acpi::physical_reader();
    let anchor = acpi::find_anchor(&mut read).map_err(|_| "anchor")?;
    let mut madt = None;
    let mut duplicate = false;
    let count = acpi::tables(&mut read, &anchor, |t| {
        if t.signature == *b"APIC" {
            duplicate |= madt.replace(*t).is_some();
        }
    })
    .map_err(|_| "root")?;
    if count != 0 || duplicate {
        return Err("ambiguous_firmware");
    }
    let found = acpi::interrupt_topology(&mut read, &madt.ok_or("no_madt")?).map_err(|_| "madt")?;
    if found.truncated
        || found.local_apics == 0
        || !found.legacy_pic_present
        || found.ioapic_count != 1
        || found.local_apic_address != 0xfee0_0000
        || found.ioapics[0].address != 0xfec0_0000
        || found.ioapics[0].interrupt_base != 0
        || interrupts::interrupts_enabled()
    {
        return Err("controller_profile");
    }
    let features = core::arch::x86_64::__cpuid(1);
    if features.edx & 0x220 != 0x220 {
        return Err("unsupported_cpu");
    }
    let (low, high): (u32, u32);
    // SAFETY: CPUID advertises both MSR and APIC. Check IA32_APIC_BASE
    // before using xAPIC MMIO. Require enabled, BSP, x2APIC disabled.
    unsafe {
        core::arch::asm!("rdmsr",in("ecx") 0x1bu32,out("eax")low,out("edx")high, options(nostack,preserves_flags));
    }
    if high != 0 || low != 0xfee0_0900 {
        return Err("local_base");
    }
    Ok(found)
}

fn mapped<T>(
    base: u64,
    writable: bool,
    operation: impl FnOnce(&mmio<'_>) -> result<T>,
) -> result<T> {
    let permissions = page_permissions {
        user: false,
        writable,
        executable: false,
        cache: cache_policy::uncached,
    };
    // SAFETY: Only fixed, verified APIC pages on the masked bootstrap CPU.
    let region =
        unsafe { map_device(base, page_size, permissions) }.map_err(|_| "mapping_failed")?;
    let outcome = operation(&mmio(&region));
    // SAFETY: No register reference escapes the operation.
    unsafe { unmap_device(region) }.map_err(|_| "unmap_failed")?;
    outcome
}

fn controllers<T>(
    write_local: bool,
    op: impl FnOnce(&mmio<'_>, &mmio<'_>, description) -> result<T>,
) -> result<T> {
    let found = topology()?;
    mapped(found.local_apic_address, write_local, |local| {
        mapped(u64::from(found.ioapics[0].address), true, |io| {
            selected(io, || op(local, io, describe(&found, local, io)?))
        })
    })
}

pub(in super::super) fn inspect() -> result<description> {
    controllers(false, |_, _, desc| Ok(desc))
}

#[cfg(feature = "apic_routing")]
mod delivery;
#[cfg(feature = "apic_routing")]
pub(in super::super) use delivery::{acknowledge, exercise, install_spurious};
