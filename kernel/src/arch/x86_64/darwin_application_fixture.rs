#![allow(dead_code)]

//! Pure expectations for the Darwin personality: what an admitted thin image
//! must look like before this kernel will enter ring three on it, and what the
//! first trap out of it must be.
//!
//! Nothing here touches hardware, so all of it is checked on the host. The
//! `dead_code` allowance above is the same one `linux_syscall.rs` carries: the
//! personality's runtime arrives in a later slice, and these expectations are
//! written and proved before the code that depends on them.
//!
//! kernel-side half of ADR 0243 is deliberately this shape: the format is read
//! kernel-side as the ELF path already reads ELF, while call policy stays in
//! the veil under ADR 0053.
use anomalous_macho_adapter::{
    darwin_trap::{self, trap, trap_class, unix_number},
    entry_point, segment,
};

/// Darwin links its own images above a four-gibibyte reservation, so a stock
/// `__TEXT` sits at 0x1_0000_0000 while this kernel places native code at
/// 0x400000. The guest's addresses are its own and are not relocated: an
/// `LC_UNIXTHREAD` entry is absolute, and sliding it would send control
/// somewhere the image never named.
pub(super) const pagezero_limit: u64 = 0x1_0000_0000;

/// The canonical lower half. An address at or above this is not a user address
/// on x86-64 whatever the image claims.
pub(super) const guest_address_limit: u64 = 0x0000_8000_0000_0000;

pub(super) const page_bytes: u64 = 4096;

/// One range the kernel is being asked to make real. A reservation yields no
/// mapping at all, so this type only ever describes memory that is backed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct mapping {
    pub address: u64,
    pub bytes: u64,
    pub file_offset: u64,
    pub file_bytes: u64,
    pub writable: bool,
    pub executable: bool,
}

impl mapping {
    /// Bytes the kernel must zero after copying: the part of the range the
    /// file does not cover. Never the whole of a reservation, which is why
    /// reservations do not reach this type.
    pub(super) fn zero_bytes(&self) -> u64 {
        self.bytes.saturating_sub(self.file_bytes)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum refusal {
    /// The entry is an `LC_MAIN` file offset, which only a dynamic linker can
    /// turn into an address. This personality holds traps and runs no linker.
    entry_needs_linker,
    /// The entry address is not inside an executable mapping of this image.
    entry_not_executable,
    /// A segment is not page aligned, so it cannot be mapped.
    unaligned,
    /// A segment claims an address this architecture has no user space for.
    outside_user_space,
    /// The guest stack overlaps a mapped segment.
    stack_overlap,
    /// The stack is not a usable aligned range below the user limit.
    stack_unusable,
    /// A reservation does not start at zero. `__PAGEZERO` exists so that a
    /// null dereference faults; a reservation elsewhere is a different claim
    /// and this personality does not know what to do with it.
    reservation_displaced,
}

/// The mapping a segment asks for, or `None` when it asks only that an address
/// range be withheld. `__PAGEZERO` is the canonical second case: four
/// gibibytes that exist so a null dereference faults. A loader that treated it
/// as zero fill would write four gibibytes before the guest ran.
pub(super) fn mapping_for(entry: &segment) -> Option<mapping> {
    if entry.reservation() {
        return None;
    }
    Some(mapping {
        address: entry.vm_address,
        bytes: entry.vm_size,
        file_offset: entry.file_offset,
        file_bytes: entry.file_size,
        writable: entry.writable(),
        executable: entry.executable(),
    })
}

fn overlaps(first: (u64, u64), second: (u64, u64)) -> bool {
    first.0 < second.0.saturating_add(second.1) && second.0 < first.0.saturating_add(first.1)
}

/// Check an admitted image against what this kernel can actually enter, and
/// answer the instruction pointer to enter at.
///
/// `load_plan` has already refused anything malformed; this refuses what is
/// well formed but unrunnable here, which is a different question and worth
/// keeping separate from the format. It takes the segments and the entry
/// rather than the plan because those are all it needs, which also means the
/// adapter needs no constructor existing only for a test.
pub(super) fn entry_for(
    segments: &[segment],
    entry: entry_point,
    stack_top: u64,
    stack_bytes: u64,
) -> Result<u64, refusal> {
    let (rip, _) = match entry {
        entry_point::unix_thread {
            instruction_pointer,
            stack_pointer,
        } => (instruction_pointer, stack_pointer),
        // LC_MAIN names a file offset, not an address.
        entry_point::main { .. } => return Err(refusal::entry_needs_linker),
    };
    if stack_bytes == 0
        || !stack_top.is_multiple_of(page_bytes)
        || !stack_bytes.is_multiple_of(page_bytes)
        || stack_bytes > stack_top
        || stack_top > guest_address_limit
    {
        return Err(refusal::stack_unusable);
    }
    let stack = (stack_top - stack_bytes, stack_bytes);
    let mut executable_entry = false;
    for entry in segments {
        if entry.reservation() {
            if entry.vm_address != 0 {
                return Err(refusal::reservation_displaced);
            }
            continue;
        }
        let Some(mapped) = mapping_for(entry) else {
            continue;
        };
        if !mapped.address.is_multiple_of(page_bytes) || !mapped.bytes.is_multiple_of(page_bytes) {
            return Err(refusal::unaligned);
        }
        let end = mapped
            .address
            .checked_add(mapped.bytes)
            .ok_or(refusal::outside_user_space)?;
        if end > guest_address_limit {
            return Err(refusal::outside_user_space);
        }
        if overlaps((mapped.address, mapped.bytes), stack) {
            return Err(refusal::stack_overlap);
        }
        if mapped.executable && rip >= mapped.address && rip < end {
            executable_entry = true;
        }
    }
    if !executable_entry {
        return Err(refusal::entry_not_executable);
    }
    Ok(rip)
}

/// Whether a trap selector is one this personality will hold. Holding is not
/// serving: the first trap is recorded and the caller stays blocked, so this
/// admits the shape of a call without implying an answer exists for it.
///
/// A BSD write to standard output is the one a freestanding image makes first,
/// and the fixture image makes exactly that.
pub(super) fn held_trap(selector: u64, arguments: [u64; 6]) -> Option<trap> {
    let call = darwin_trap::classify(selector)?;
    if call.class != trap_class::unix || call.number != unix_number::write {
        return None;
    }
    // Standard output, a nonzero buffer, a bounded count, and nothing in the
    // registers Darwin does not use for this call.
    (arguments[0] == 1
        && arguments[1] != 0
        && arguments[2] > 0
        && arguments[2] <= page_bytes
        && arguments[3..] == [0, 0, 0])
    .then_some(call)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anomalous_macho_adapter::{vm_prot_execute, vm_prot_none, vm_prot_read, vm_prot_write};

    fn text(address: u64, bytes: u64) -> segment {
        segment {
            name: anomalous_macho_adapter::short_name::default(),
            section_count: 0,
            flags: 0,
            vm_address: address,
            vm_size: bytes,
            file_offset: 0,
            file_size: bytes,
            initial_protection: vm_prot_read | vm_prot_execute,
            max_protection: vm_prot_read | vm_prot_execute,
        }
    }

    fn pagezero() -> segment {
        segment {
            name: anomalous_macho_adapter::short_name::default(),
            section_count: 0,
            flags: 0,
            vm_address: 0,
            vm_size: pagezero_limit,
            file_offset: 0,
            file_size: 0,
            initial_protection: vm_prot_none,
            max_protection: vm_prot_none,
        }
    }

    #[test]
    fn a_reservation_asks_for_no_mapping_at_all() {
        // The bug this guards is writing four gibibytes of zeroes before the
        // guest runs, which is what treating __PAGEZERO as zero fill means.
        assert_eq!(mapping_for(&pagezero()), None);
        let mapped = mapping_for(&text(pagezero_limit, 0x1000)).unwrap();
        assert!(mapped.executable && !mapped.writable);
        assert_eq!(mapped.zero_bytes(), 0);
    }

    #[test]
    fn a_partly_backed_segment_zeroes_only_the_uncovered_tail() {
        let mut data = text(pagezero_limit, 0x3000);
        data.initial_protection = vm_prot_read | vm_prot_write;
        data.max_protection = vm_prot_read | vm_prot_write;
        data.file_size = 0x1000;
        let mapped = mapping_for(&data).unwrap();
        assert!(mapped.writable && !mapped.executable);
        assert_eq!(mapped.zero_bytes(), 0x2000);
    }

    #[test]
    fn an_absolute_entry_inside_an_executable_segment_is_the_one_entered() {
        let image = (
            &[pagezero(), text(pagezero_limit, 0x1000)],
            entry_point::unix_thread {
                instruction_pointer: pagezero_limit + 0x168,
                stack_pointer: 0x7ffe_fff0_0000,
            },
        );
        assert_eq!(
            entry_for(image.0, image.1, 0x7ffe_fff0_0000, 0x4000),
            Ok(pagezero_limit + 0x168)
        );
    }

    #[test]
    fn an_entry_outside_every_executable_segment_is_refused() {
        let image = (
            &[pagezero(), text(pagezero_limit, 0x1000)],
            entry_point::unix_thread {
                instruction_pointer: pagezero_limit + 0x1000,
                stack_pointer: 0x7ffe_fff0_0000,
            },
        );
        assert_eq!(
            entry_for(image.0, image.1, 0x7ffe_fff0_0000, 0x4000),
            Err(refusal::entry_not_executable)
        );
    }

    #[test]
    fn an_lc_main_entry_is_refused_because_no_linker_runs_here() {
        let image = (
            &[pagezero(), text(pagezero_limit, 0x1000)],
            entry_point::main {
                file_offset: 0x168,
                stack_size: 0,
            },
        );
        assert_eq!(
            entry_for(image.0, image.1, 0x7ffe_fff0_0000, 0x4000),
            Err(refusal::entry_needs_linker)
        );
    }

    #[test]
    fn a_stack_over_a_mapped_segment_is_refused() {
        let image = (
            &[pagezero(), text(pagezero_limit, 0x4000)],
            entry_point::unix_thread {
                instruction_pointer: pagezero_limit,
                stack_pointer: pagezero_limit + 0x2000,
            },
        );
        assert_eq!(
            entry_for(image.0, image.1, pagezero_limit + 0x2000, 0x1000),
            Err(refusal::stack_overlap)
        );
    }

    #[test]
    fn an_unusable_stack_is_refused_before_anything_is_mapped() {
        let image = (
            &[pagezero(), text(pagezero_limit, 0x1000)],
            entry_point::unix_thread {
                instruction_pointer: pagezero_limit,
                stack_pointer: 0x7ffe_fff0_0000,
            },
        );
        for (top, bytes) in [
            (0x7ffe_fff0_0000, 0),
            (0x7ffe_fff0_0800, 0x1000),
            (0x7ffe_fff0_0000, 0x800),
            (0x1000, 0x2000),
            (guest_address_limit + page_bytes, 0x1000),
        ] {
            assert_eq!(
                entry_for(image.0, image.1, top, bytes),
                Err(refusal::stack_unusable)
            );
        }
    }

    #[test]
    fn a_segment_outside_the_canonical_lower_half_is_refused() {
        let image = (
            &[pagezero(), text(guest_address_limit, 0x1000)],
            entry_point::unix_thread {
                instruction_pointer: guest_address_limit,
                stack_pointer: 0x7ffe_fff0_0000,
            },
        );
        assert_eq!(
            entry_for(image.0, image.1, 0x7ffe_fff0_0000, 0x4000),
            Err(refusal::outside_user_space)
        );
    }

    #[test]
    fn a_reservation_away_from_zero_is_refused_rather_than_guessed_at() {
        let mut displaced = pagezero();
        displaced.vm_address = pagezero_limit;
        displaced.vm_size = 0x1000;
        let image = (
            &[displaced, text(pagezero_limit * 2, 0x1000)],
            entry_point::unix_thread {
                instruction_pointer: pagezero_limit * 2,
                stack_pointer: 0x7ffe_fff0_0000,
            },
        );
        assert_eq!(
            entry_for(image.0, image.1, 0x7ffe_fff0_0000, 0x4000),
            Err(refusal::reservation_displaced)
        );
    }

    #[test]
    fn the_first_trap_held_is_a_bsd_write_to_standard_output() {
        let selector = darwin_trap::unix_selector(unix_number::write);
        assert_eq!(
            held_trap(selector, [1, pagezero_limit + 0x180, 10, 0, 0, 0]),
            Some(trap {
                class: trap_class::unix,
                number: unix_number::write
            })
        );
        // A Mach trap is a different class and is not held by this profile.
        assert_eq!(
            held_trap(
                darwin_trap::mach_selector(darwin_trap::mach_trap::task_self_trap).unwrap(),
                [0; 6]
            ),
            None
        );
        // The bare Linux number must not be mistaken for a Darwin write: the
        // class byte is what tells them apart on x86-64.
        assert_eq!(
            held_trap(u64::from(unix_number::write), [1, 1, 1, 0, 0, 0]),
            None
        );
    }

    #[test]
    fn a_write_with_unexpected_registers_is_not_held() {
        let selector = darwin_trap::unix_selector(unix_number::write);
        let good = [1, pagezero_limit + 0x180, 10, 0, 0, 0];
        for (index, value) in [
            (0, 2),
            (1, 0),
            (2, 0),
            (2, page_bytes + 1),
            (3, 1),
            (4, 1),
            (5, 1),
        ] {
            let mut arguments = good;
            arguments[index] = value;
            assert_eq!(held_trap(selector, arguments), None, "index {index}");
        }
    }
}
