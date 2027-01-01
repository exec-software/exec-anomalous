use super::{calendar, ports, result, sample, wired};
use crate::arch::x86_64::{acpi, interrupts, pci, platform_permit};
use core::{arch::asm, fmt::Write};

struct cmos;

impl ports for cmos {
    fn select(&mut self, index: u8) {
        // SAFETY: Only the privileged, interrupt-masked BSP can select a
        // CMOS register here. The selection always requests NMI masking.
        unsafe {
            asm!("out 0x70, al", in("al") index, options(nostack, preserves_flags));
        }
    }

    fn data(&mut self) -> u8 {
        let byte: u8;
        // SAFETY: A fixed read-only register was selected by this BSP.
        // Register C (read-to-acknowledge) is never selected.
        unsafe {
            asm!("in al, 0x71", out("al") byte, options(nostack, preserves_flags));
        }
        byte
    }
}

fn authorized() -> bool {
    let vendor = core::arch::x86_64::__cpuid(0x4000_0000);
    if interrupts::interrupts_enabled()
        || [vendor.ebx, vendor.ecx, vendor.edx]
            != [
                u32::from_le_bytes(*b"TCGT"),
                u32::from_le_bytes(*b"CGTC"),
                u32::from_le_bytes(*b"GTCG"),
            ]
    {
        return false;
    }
    // SAFETY: The BSP owns both selectors after enumeration. Check the
    // q35 bridge and restore CF8 before reading the unique host permit.
    unsafe {
        let saved: u32;
        asm!("in eax, dx", in("dx") 0xcf8u16, out("eax") saved, options(nostack, preserves_flags));
        let q35 = pci::read_config(pci::selector, 0) == 0x29c0_8086;
        asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") saved, options(nostack, preserves_flags));
        q35 && platform_permit::item(b"opt/anomalous/rtc") == Some(*b"q35-rtc-v1")
    }
}

fn run() -> result<calendar> {
    if !authorized() {
        return Err("not_authorized");
    }
    let mut read = acpi::physical_reader();
    let anchor = acpi::find_anchor(&mut read).map_err(|_| "anchor")?;
    let mut table = None;
    let mut duplicate = false;
    let rejected = acpi::tables(&mut read, &anchor, |entry| {
        if entry.signature == *b"FACP" {
            duplicate |= table.replace(*entry).is_some();
        }
    })
    .map_err(|_| "root")?;
    let fadt = table.ok_or("fadt_absent")?;
    let mut bytes = [0; 8];
    if rejected != 0
        || duplicate
        || fadt.revision < 3
        || fadt.length < 116
        || !read(fadt.address.checked_add(108).ok_or("fadt")?, &mut bytes)
        || !wired(bytes)
    {
        return Err("fadt");
    }
    let idle: u8;
    // SAFETY: On this fixture 0x70 reads as 0xff. Check compatibility
    // with Threshold's selector convention, never infer NMI state from it.
    unsafe {
        asm!("in al, 0x70", out("al") idle, options(nostack, preserves_flags));
    }
    if idle != 0xff {
        return Err("selector");
    }
    sample(&mut cmos)
}

pub(in crate::arch::x86_64) fn report(serial: &mut impl Write) {
    match run() {
        Ok(t) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.rtc.sampled","level":"info","year":{},"month":{},"day":{},"hour":{},"minute":{},"second":{},"binary":{},"hour24":{},"battery_valid":true,"stable":true,"nmi_mask_requested":true}}"#,
                t.year, t.month, t.day, t.hour, t.minute, t.second, t.binary, t.hour24
            );
        }
        Err(reason) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"platform.rtc.refused","level":"warn","reason":"{reason}"}}"#
            );
        }
    }
}
