//! Bounded Mach-O admission, observed trap shapes and the expected BSD return.
//! The Ny veil decides what to do with each invocation (ADR 0259).
#![forbid(unsafe_code)]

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
    #[cfg(test)]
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
/// serving: the first trap is recorded while the caller is blocked. This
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

use super::darwin_mapping::{darwin_stack_bytes, darwin_stack_top};
use super::scheduler_test::scheduler_frame;

pub(super) const fixture_size: usize = 403;
pub(super) const entry_rip: u64 = pagezero_limit + 0x168;
pub(super) const write_return: u64 = entry_rip + 24;
pub(super) const exit_return: u64 = entry_rip + 33;
pub(super) const message: &[u8; 10] = b"anomalous\n";

/// Only the project-generated static fixture may enter this controller.
/// The general image inspector also accepts layouts needing dyld or a slide.
pub(super) fn admit_fixture(bytes: &[u8]) -> Result<u64, &'static str> {
    use anomalous_macho_adapter as macho;
    let plan = macho::inspect(bytes).map_err(|_| "macho_format")?;
    let [zero, text] = plan.segments() else {
        return Err("macho_segments");
    };
    let rx = macho::vm_prot_read | macho::vm_prot_execute;
    if bytes.len() != fixture_size
        || plan.file_type() != macho::mh_execute
        || plan.flags() != macho::mh_noundefs
        || plan.requires_dylinker()
        || plan.chained_fixups()
        || plan.dylib_count() != 0
        || !zero.name.matches("__PAGEZERO")
        || !zero.reservation()
        || zero.vm_size != pagezero_limit
        || !text.name.matches("__TEXT")
        || text.vm_address != pagezero_limit
        || text.vm_size != page_bytes
        || text.file_offset != 0
        || text.file_size != bytes.len() as u64
        || text.initial_protection != rx
        || text.max_protection != rx
        || plan.entry()
            != (entry_point::unix_thread {
                instruction_pointer: entry_rip,
                stack_pointer: darwin_stack_top,
            })
    {
        return Err("macho_profile");
    }
    // Pin the instruction stream independently of the host generator.
    // MOV write, MOV fd, LEA message, MOV len, SYSCALL, MOV exit, XOR edi, SYSCALL.
    let code = &bytes[(entry_rip - pagezero_limit) as usize..];
    if code[..33]
        != [
            0xb8, 4, 0, 0, 2, 0xbf, 1, 0, 0, 0, 0x48, 0x8d, 0x35, 16, 0, 0, 0, 0xba, 10, 0, 0, 0,
            0x0f, 5, 0xb8, 1, 0, 0, 2, 0x31, 0xff, 0x0f, 5,
        ]
        || &code[33..] != message
    {
        return Err("macho_payload");
    }
    entry_for(
        plan.segments(),
        plan.entry(),
        darwin_stack_top,
        darwin_stack_bytes,
    )
    .map_err(|_| "macho_entry")
}

/// The request sequence travels separately in R10 on the native gate.
pub(super) fn record(frame: scheduler_frame) -> [u8; 56] {
    let words = [
        frame.accumulator,
        frame.destination_index,
        frame.source_index,
        frame.data,
        frame.register_10,
        frame.register_8,
        frame.register_9,
    ];
    let mut bytes = [0; 56];
    for (slot, word) in bytes.chunks_exact_mut(8).zip(words) {
        slot.copy_from_slice(&word.to_le_bytes());
    }
    bytes
}

/// The only fields a BSD completion may change (ADR 0242).
pub(super) fn returned_frame(
    mut before: scheduler_frame,
    result: u64,
    secondary: u64,
    carry: u64,
) -> Option<scheduler_frame> {
    if carry > 1 {
        return None;
    }
    before.accumulator = result;
    before.data = secondary;
    before.flags = (before.flags & !1) | carry;
    Some(before)
}

pub(super) fn matches_write(frame: scheduler_frame) -> bool {
    held_trap(
        frame.accumulator,
        [
            frame.destination_index,
            frame.source_index,
            frame.data,
            frame.register_10,
            frame.register_8,
            frame.register_9,
        ],
    )
    .is_some()
        && frame.instruction_pointer == write_return
        && frame.stack_pointer == darwin_stack_top
        && frame.source_index == exit_return
        && frame.data == message.len() as u64
}

pub(super) fn matches_exit(frame: scheduler_frame) -> bool {
    frame.accumulator == darwin_trap::unix_selector(unix_number::exit)
        && frame.destination_index == 0
        && frame.instruction_pointer == exit_return
        && frame.stack_pointer == darwin_stack_top
        && frame.source_index == exit_return
        && frame.data == 0
        && [frame.register_10, frame.register_8, frame.register_9] == [0; 3]
}

#[cfg(test)]
mod reply_tests {
    use super::*;

    #[test]
    fn register_record_keeps_the_selector_and_all_six_arguments() {
        let mut frame = scheduler_frame::initial(entry_rip);
        frame.accumulator = 0xfedc_ba98_0200_0004;
        frame.destination_index = 1;
        frame.source_index = exit_return;
        frame.data = 10;
        frame.register_10 = 4;
        frame.register_8 = 5;
        frame.register_9 = u64::MAX;
        let bytes = record(frame);
        for (word, expected) in
            bytes
                .chunks_exact(8)
                .zip([frame.accumulator, 1, exit_return, 10, 4, 5, u64::MAX])
        {
            assert_eq!(word, expected.to_le_bytes());
        }
    }

    #[test]
    fn bsd_return_preserves_every_other_word_and_flag_bit() {
        let mut before = scheduler_frame::initial(write_return);
        before.flags = 0x25_0fd6;
        before.register_11 = before.flags;
        before.counter = write_return;
        before.accumulator = 0x2000004;
        before.data = 10;
        let failure = returned_frame(before, 9, 0, 1).unwrap();
        assert_eq!(
            failure,
            scheduler_frame {
                accumulator: 9,
                data: 0,
                flags: 0x25_0fd7,
                ..before
            }
        );
        assert_eq!(
            returned_frame(failure, 17, 28, 0),
            Some(scheduler_frame {
                accumulator: 17,
                data: 28,
                ..before
            })
        );
        for invalid in [2, 4, 0x202, u64::MAX] {
            assert_eq!(returned_frame(before, 10, 0, invalid), None);
        }
    }

    #[test]
    fn held_sites_bind_the_full_pointer_stack_count_and_status() {
        let mut frame = scheduler_frame::initial(write_return);
        frame.accumulator = 0x2000004;
        frame.destination_index = 1;
        frame.stack_pointer = darwin_stack_top;
        frame.source_index = exit_return;
        frame.data = 10;
        assert!(matches_write(frame));
        assert!(!matches_write(scheduler_frame {
            source_index: 0x189,
            ..frame
        }));
        assert!(!matches_write(scheduler_frame {
            instruction_pointer: exit_return,
            ..frame
        }));
        assert!(!matches_write(scheduler_frame { data: 9, ..frame }));
        let exit = scheduler_frame {
            accumulator: 0x2000001,
            instruction_pointer: exit_return,
            destination_index: 0,
            data: 0,
            ..frame
        };
        assert!(matches_exit(exit));
        assert!(!matches_exit(scheduler_frame {
            destination_index: 1,
            ..exit
        }));
        assert!(!matches_exit(scheduler_frame {
            stack_pointer: darwin_stack_top - 16,
            ..exit
        }));
        assert!(!matches_exit(scheduler_frame {
            accumulator: 1,
            ..exit
        }));
    }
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
