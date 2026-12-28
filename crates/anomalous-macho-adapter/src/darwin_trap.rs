//! Darwin trap numbering and the return contract a Darwin caller expects.
//!
//! Three things differ from Linux and none of them is cosmetic.
//!
//! First, the number in RAX is not a number: its top byte selects a *class*,
//! and the call number is the low 24 bits. Normalizing the low 32 bits as a
//! signed value, which the Linux veil does under ADR 0053, loses the class.
//!
//! Second, the BSD class signals failure with the **carry flag** and a
//! *positive* errno in RAX. Linux returns a negative errno and leaves flags
//! alone. A Darwin caller reads `jc` or `setc` immediately after `syscall`, so
//! a reply that sets RAX correctly but leaves the carry flag clear is read as
//! success returning an errno-shaped value.
//!
//! Third, the Mach class does not use the carry flag at all. A Mach trap
//! returns `kern_return_t` in RAX, where zero is success. The two classes
//! therefore need different reply encodings, not one with a flag.
//!
//! The class encoding is **x86-64 only**. On arm64 a Darwin BSD call carries
//! the plain number with no class prefix, so nothing here transfers to that
//! architecture unchanged.
//!
//! Implemented from published headers and measured behaviour. No Apple source
//! is transcribed; see ADR 0240 and the project notice.

/// The class occupies the top byte of the 32-bit trap selector.
pub const class_shift: u32 = 24;
pub const class_mask: u64 = 0xff00_0000;
pub const number_mask: u64 = 0x00ff_ffff;

pub const class_mach: u64 = 1;
pub const class_unix: u64 = 2;
pub const class_machdep: u64 = 3;
pub const class_diagnostic: u64 = 4;

/// `KERN_SUCCESS`.
pub const kern_success: u32 = 0;

/// The handful of BSD numbers the first checkpoint needs. Darwin inherits the
/// 4.3BSD numbering, so these are unrelated to the Linux numbers for the same
/// names. Listed because they are measured against, not because the set is
/// complete. Each was read from the published number table rather than from
/// memory.
pub mod unix_number {
    pub const exit: u32 = 1;
    pub const read: u32 = 3;
    pub const write: u32 = 4;
    pub const open: u32 = 5;
    pub const close: u32 = 6;
    /// Entry 71 is also spelled `mmap` in the published table, but it is the
    /// retired 4.3BSD call and resolves to `nosys`. 197 is the live one.
    pub const mmap: u32 = 197;
}

/// Mach traps are spelled as negative numbers in userspace headers; the trap
/// selector carries the magnitude in the Mach class. Use
/// [`mach_selector`] rather than writing the encoding out by hand.
///
/// The published trap table is not dense: index 30 sits between
/// `host_self_trap` and `mach_msg_trap` and is unused. `classify` accepts any
/// non-zero number in the Mach class and leaves validity to the veil, which is
/// the right split — the kernel does not hold a table of foreign calls — but it
/// does mean a recognised class is not a recognised trap.
pub mod mach_trap {
    pub const mach_reply_port: i32 = -26;
    pub const thread_self_trap: i32 = -27;
    pub const task_self_trap: i32 = -28;
    pub const host_self_trap: i32 = -29;
    pub const mach_msg_trap: i32 = -31;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum trap_class {
    mach,
    unix,
    machdep,
    diagnostic,
}

impl trap_class {
    pub fn code(self) -> u64 {
        match self {
            Self::mach => class_mach,
            Self::unix => class_unix,
            Self::machdep => class_machdep,
            Self::diagnostic => class_diagnostic,
        }
    }

    /// Whether this class reports failure through the carry flag. Only the BSD
    /// class does; Mach traps return a `kern_return_t` instead.
    pub fn uses_carry(self) -> bool {
        matches!(self, Self::unix)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct trap {
    pub class: trap_class,
    pub number: u32,
}

/// Split a Darwin trap selector. Returns `None` for an unknown class or a zero
/// call number, which no class defines. The selector occupies the low 32 bits;
/// a caller that leaves high bits set in RAX is not making a Darwin call, so
/// those are refused rather than masked away.
pub fn classify(selector: u64) -> Option<trap> {
    if selector >> 32 != 0 {
        return None;
    }
    let number = (selector & number_mask) as u32;
    if number == 0 {
        return None;
    }
    let class = match (selector & class_mask) >> class_shift {
        c if c == class_mach => trap_class::mach,
        c if c == class_unix => trap_class::unix,
        c if c == class_machdep => trap_class::machdep,
        c if c == class_diagnostic => trap_class::diagnostic,
        _ => return None,
    };
    Some(trap { class, number })
}

/// Build the selector a BSD call arrives as on x86-64. An arm64 caller passes
/// the bare number instead, so this encoding must not be applied there.
pub fn unix_selector(number: u32) -> u64 {
    (class_unix << class_shift) | u64::from(number & number_mask as u32)
}

/// Build the selector a Mach trap arrives as, from the negative number the
/// headers spell it with.
pub fn mach_selector(number: i32) -> Option<u64> {
    let magnitude = number.checked_neg()?;
    if magnitude <= 0 || magnitude as u64 > number_mask {
        return None;
    }
    Some((class_mach << class_shift) | magnitude as u64)
}

/// What a Darwin caller must observe when its trap returns.
///
/// This is deliberately not a single scalar. The BSD class needs the carry
/// flag, and several BSD calls return a second value in RDX, which is how
/// `fork` distinguishes parent from child and how `pipe` returns both
/// descriptors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum reply {
    /// BSD success: carry clear, result in RAX, optional second value in RDX.
    unix_success { value: u64, secondary: u64 },
    /// BSD failure: carry set, positive errno in RAX.
    unix_failure { errno: u32 },
    /// Mach trap result: `kern_return_t` in RAX, carry untouched.
    mach_result { kern_return: u32 },
}

impl reply {
    pub fn success(value: u64) -> Self {
        Self::unix_success {
            value,
            secondary: 0,
        }
    }

    pub fn failure(errno: u32) -> Self {
        Self::unix_failure { errno }
    }

    /// The value the caller reads from RAX.
    pub fn primary(self) -> u64 {
        match self {
            Self::unix_success { value, .. } => value,
            Self::unix_failure { errno } => u64::from(errno),
            Self::mach_result { kern_return } => u64::from(kern_return),
        }
    }

    /// The value the caller reads from RDX, which it reads only for the calls
    /// that define one.
    pub fn secondary(self) -> u64 {
        match self {
            Self::unix_success { secondary, .. } => secondary,
            _ => 0,
        }
    }

    /// Whether the carry flag must be set when control returns.
    pub fn carry(self) -> bool {
        matches!(self, Self::unix_failure { .. })
    }

    pub fn is_failure(self) -> bool {
        match self {
            Self::unix_success { .. } => false,
            Self::unix_failure { .. } => true,
            Self::mach_result { kern_return } => kern_return != kern_success,
        }
    }

    /// Whether writing one scalar into the caller's return register is enough
    /// to deliver this reply faithfully.
    ///
    /// The veil completion under ADR 0053 writes exactly one register and
    /// never the caller's saved flags, so every reply for which this is false
    /// is currently inexpressible. It is false for every BSD failure and for
    /// any success carrying a second value. Kept as a predicate rather than a
    /// comment so the limit is tested rather than remembered.
    pub fn fits_scalar_return(self) -> bool {
        !self.carry() && self.secondary() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_class_is_the_top_byte_and_the_number_is_the_low_twenty_four_bits() {
        let write = classify(unix_selector(unix_number::write)).unwrap();
        assert_eq!(write.class, trap_class::unix);
        assert_eq!(write.number, unix_number::write);
        assert_eq!(unix_selector(unix_number::write), 0x0200_0004);
        assert_eq!(unix_selector(unix_number::mmap), 0x0200_00c5);
    }

    #[test]
    fn the_same_number_in_two_classes_is_two_different_calls() {
        let as_unix = classify(0x0200_001f).unwrap();
        let as_mach = classify(0x0100_001f).unwrap();
        assert_eq!(as_unix.number, as_mach.number);
        assert_ne!(as_unix.class, as_mach.class);
        // This is the distinction a signed low-32-bit normalization destroys.
        assert_eq!(0x0200_001f_u64 as u32 as i32 as i64, 0x0200_001f);
        assert_eq!(0x0100_001f_u64 as u32 as i32 as i64, 0x0100_001f);
        assert_ne!(0x0200_001f_u64, 0x0100_001f_u64);
    }

    #[test]
    fn mach_traps_encode_the_magnitude_of_the_negative_number_headers_spell() {
        assert_eq!(mach_selector(mach_trap::mach_msg_trap), Some(0x0100_001f));
        let trap = classify(mach_selector(mach_trap::task_self_trap).unwrap()).unwrap();
        assert_eq!(trap.class, trap_class::mach);
        assert_eq!(trap.number, 28);
    }

    #[test]
    fn a_positive_or_zero_mach_number_is_not_a_trap() {
        assert_eq!(mach_selector(0), None);
        assert_eq!(mach_selector(26), None);
        assert_eq!(mach_selector(i32::MIN), None);
    }

    #[test]
    fn an_unknown_class_or_a_zero_call_number_is_refused() {
        assert_eq!(classify(0x0000_0004), None);
        assert_eq!(classify(0x0500_0004), None);
        assert_eq!(classify(0xff00_0004), None);
        assert_eq!(classify(0x0200_0000), None);
        assert_eq!(classify(0), None);
    }

    #[test]
    fn high_bits_above_the_selector_are_refused_rather_than_masked() {
        let selector = unix_selector(unix_number::write);
        assert!(classify(selector).is_some());
        assert_eq!(classify(selector | 1 << 32), None);
        assert_eq!(classify(u64::MAX), None);
    }

    #[test]
    fn a_bsd_failure_needs_the_carry_flag_and_no_scalar_return_can_carry_it() {
        let denied = reply::failure(1);
        assert!(denied.carry() && denied.is_failure());
        // A Darwin caller reads the errno as positive, unlike Linux.
        assert_eq!(denied.primary(), 1);
        // The limit this records: the veil completion writes one register and
        // never the caller's saved flags, so this reply cannot be delivered.
        assert!(!denied.fits_scalar_return());
    }

    #[test]
    fn a_plain_bsd_success_fits_a_single_register() {
        let wrote = reply::success(12);
        assert!(!wrote.carry() && !wrote.is_failure());
        assert_eq!((wrote.primary(), wrote.secondary()), (12, 0));
        assert!(wrote.fits_scalar_return());
    }

    #[test]
    fn a_second_return_value_does_not_fit_a_single_register() {
        let forked = reply::unix_success {
            value: 4242,
            secondary: 1,
        };
        assert!(!forked.carry());
        assert_eq!(forked.secondary(), 1);
        assert!(!forked.fits_scalar_return());
    }

    #[test]
    fn mach_results_never_use_the_carry_flag() {
        let ok = reply::mach_result {
            kern_return: kern_success,
        };
        let denied = reply::mach_result { kern_return: 5 };
        assert!(!ok.carry() && !denied.carry());
        assert!(!ok.is_failure() && denied.is_failure());
        // A failing Mach trap is deliverable today; a failing BSD call is not.
        assert!(denied.fits_scalar_return());
        assert!(!reply::failure(5).fits_scalar_return());
        assert!(trap_class::unix.uses_carry());
        for class in [
            trap_class::mach,
            trap_class::machdep,
            trap_class::diagnostic,
        ] {
            assert!(!class.uses_carry());
        }
    }
}
