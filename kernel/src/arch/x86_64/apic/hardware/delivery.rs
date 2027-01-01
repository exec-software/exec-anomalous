//! One diagnostic transfer to an otherwise masked vector. No scheduler,
//! application, or regular PIC handler owns the local APIC mapping.
use super::*;
use crate::arch::x86_64::{descriptors, idt};
use core::sync::atomic::{AtomicU64, Ordering};

const vector: u32 = 0x25;
const bit: u32 = 1 << (vector - 32);
const spurious: usize = 0xf0;
static active: AtomicU64 = AtomicU64::new(0);
static ticks: AtomicU64 = AtomicU64::new(0);

core::arch::global_asm!(".global apic_test_spurious", "apic_test_spurious:", "iretq");
unsafe extern "C" {
    fn apic_test_spurious();
}

pub(in crate::arch::x86_64) fn acknowledge() -> bool {
    let base = active.load(Ordering::Acquire);
    if base == 0 {
        return false;
    }
    // SAFETY: Only armed while the sole BSP owns this mapped LAPIC page.
    // Interrupt gates clear IF. A PIC or software IRQ5 cannot supply ISR[37].
    unsafe {
        if core::ptr::read_volatile((base + 0x110) as *const u32) & bit == 0 {
            return false;
        }
        core::ptr::write_volatile((base + 0xb0) as *mut u32, 0);
        if core::ptr::read_volatile((base + 0x110) as *const u32) & bit != 0 {
            return false;
        }
        crate::time::advance_from_interrupt();
    }
    ticks.fetch_add(1, Ordering::Release);
    true
}

/// # Safety
/// Called only by the one-shot BSP IDT initializer with IF and NMI masked.
pub(in crate::arch::x86_64) unsafe fn install_spurious() -> bool {
    // SAFETY: The diagnostic reserves gate 255 for the lifetime of this IDT.
    // The spurious path executes an IRETQ without writing an EOI.
    unsafe {
        idt::install_gate(
            255,
            apic_test_spurious as *const () as u64,
            descriptors::kernel_code_selector,
            0,
            idt::interrupt_gate_attributes,
        )
    }
}

fn transfer(local: &mmio<'_>, io: &mmio<'_>, desc: description) -> result<()> {
    let timer = route {
        vector,
        ..desc.timer
    };
    let old = local.read(spurious);
    if timer.pin != 2
        || timer.level
        || timer.low
        || desc.controller.pins != 24
        || desc.controller.local_id != 0
        || local.read(0x80) != 0
        || old & !0x100 != 0xff
        || (local.read(0x210) | local.read(0x110)) & bit != 0
    {
        return Err("route_profile");
    }
    stage(io, timer, desc.controller.local_id)?;
    local.write(spurious, old | 0x100);
    let outcome = (|| {
        if local.read(spurious) != old | 0x100 {
            return Err("enable_local");
        }
        ticks.store(0, Ordering::Release);
        active.store(local.0.base(), Ordering::Release);
        write_checked(io, timer.index(), timer.word() & !masked)?;
        if !interrupts::enable_external_interrupts() {
            return Err("delivery");
        }
        for _ in 0..8_000_000 {
            if ticks.load(Ordering::Acquire) >= 8 {
                break;
            }
            core::hint::spin_loop();
        }
        interrupts::disable_interrupts();
        if ticks.load(Ordering::Acquire) < 8 {
            return Err("timeout");
        }
        Ok(())
    })();
    // Re-mask first. Drain a pending final edge before retiring the handler.
    restore(io, timer)?;
    for _ in 0..4096 {
        if local.read(0x210) & bit == 0 {
            break;
        }
        // SAFETY: All PIC sources remain masked. The APIC handler and
        // mapping are still live until the final IRR and ISR check below.
        unsafe {
            core::arch::asm!("sti", "nop", "cli", options(nostack));
        }
    }
    if (local.read(0x210) | local.read(0x110)) & bit != 0 {
        return Err("route_restore");
    }
    active.store(0, Ordering::Release);
    local.write(spurious, old);
    if local.read(spurious) != old {
        return Err("route_restore");
    }
    outcome
}

pub(in crate::arch::x86_64) fn exercise() -> result<()> {
    // Restrict active delivery to the TCG test machine. No IOAPIC routing
    // on a hardware boot or a different hypervisor.
    let leaf = core::arch::x86_64::__cpuid(0x4000_0000);
    if [leaf.ebx, leaf.ecx, leaf.edx]
        != [
            u32::from_le_bytes(*b"TCGT"),
            u32::from_le_bytes(*b"CGTC"),
            u32::from_le_bytes(*b"GTCG"),
        ]
    {
        return Err("hypervisor");
    }
    interrupts::test_timer_transfer(|| {
        // SAFETY: This diagnostic is the only firmware port user while
        // external interrupts are masked on the sole running BSP.
        if !unsafe {
            crate::arch::x86_64::platform_permit::matches(b"opt/anomalous/apic", b"q35-timer-v1")
        } {
            return Err("not_authorized");
        }
        controllers(true, |local, io, description| {
            let outcome = transfer(local, io, description);
            // Also revoke the IRQ-side pointer on fatal restore failures,
            // before the mapping guard can withdraw the borrowed leaf.
            active.store(0, Ordering::Release);
            outcome
        })
    })
}
