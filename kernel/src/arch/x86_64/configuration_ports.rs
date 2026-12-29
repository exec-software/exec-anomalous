//! The bus's configuration space, through the two ports that address it.
//!
//! One pair of ports addresses every function on the bus: an address is
//! latched into the selector and the data port then answers for it. That makes
//! the pair a single shared resource, which is why reading it is only sound
//! under the conditions [ADR 0288](../../../docs/adr/0288-read-the-bus-once.md)
//! sets out -- one processor, interrupts masked, nobody else using the latch.
//!
//! This lived in the probe, which is where the first caller happened to be. It
//! is not a probe's: it is how this architecture reaches the bus at all, and a
//! second caller would otherwise have written the same four instructions
//! again.

use super::device_region::configuration_access;

/// The configuration space, reached through the selector and data ports.
#[cfg(not(test))]
pub(super) struct ports;

#[cfg(not(test))]
impl configuration_access for ports {
    fn read(&mut self, address: u32) -> u32 {
        use core::arch::asm;
        // SAFETY: the caller runs on the single bootstrap processor with
        // interrupts masked and no competing user of the selector, as
        // ADR 0288 requires. Only the address latch is written here and the
        // data port is read.
        unsafe {
            let value: u32;
            asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") address, options(nostack, preserves_flags));
            asm!("in eax, dx", in("dx") 0xcfcu16, out("eax") value, options(nostack, preserves_flags));
            value
        }
    }

    fn write(&mut self, address: u32, value: u32) {
        use core::arch::asm;
        // SAFETY: as above. A caller writes only registers it has just read,
        // or the one bit it means to set; see ADR 0288.
        unsafe {
            asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") address, options(nostack, preserves_flags));
            asm!("out dx, eax", in("dx") 0xcfcu16, in("eax") value, options(nostack, preserves_flags));
        }
    }
}

/// Read the selector, so a caller can put back what it found.
///
/// Anything that touches the bus borrows a latch somebody else may be using.
/// Reading it first and writing it back last is what makes the borrow
/// invisible, and it is the one thing every caller of [`ports`] has to do.
#[cfg(not(test))]
pub(super) fn selector() -> u32 {
    use core::arch::asm;
    // SAFETY: a read of the address latch alone, which changes nothing.
    unsafe {
        let before: u32;
        asm!("in eax, dx", in("dx") 0xcf8u16, out("eax") before, options(nostack, preserves_flags));
        before
    }
}

/// Put the selector back.
///
/// # Safety
///
/// `value` must be what [`selector`] returned before the caller touched the
/// bus; writing anything else leaves the latch pointing somewhere its owner
/// did not choose.
#[cfg(not(test))]
pub(super) unsafe fn restore_selector(value: u32) {
    use core::arch::asm;
    // SAFETY: the caller supplies the value it read, per the contract above.
    unsafe {
        asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") value, options(nostack, preserves_flags));
    }
}
