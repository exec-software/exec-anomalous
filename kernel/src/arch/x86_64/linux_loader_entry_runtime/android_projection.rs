#![forbid(unsafe_code)]

//! After random initialization, only publish registers identified as
//! inputs by this test profile. The complete frame stays in the supervisor.

pub(in crate::arch::x86_64) fn arguments(sequence: u64, raw: [u64; 6]) -> Option<[u64; 6]> {
    match sequence {
        11 => Some([raw[0], 0, 0, 0, 0, 0]),
        // All six inputs are public for the pinned allocation. Refuse an
        // unexpected tuple before it can expose scratch registers.
        12 if raw == [0, 0xc000, 3, 0x22, 0xffff_ffff, 0] => Some(raw),
        // Only the leading three registers belong to the protection
        // request. Never expose the previous mapping's scratch arguments.
        13 if matches!(raw, [0x1_8000_0000, 0x4000, 0, ..]) => {
            Some([raw[0], raw[1], raw[2], 0, 0, 0])
        }
        // Only the new descriptor address and the null old-stack destination.
        14 if matches!(raw, [0x7fff_0000_e930, 0, ..]) => Some([raw[0], raw[1], 0, 0, 0, 0]),
        // The stack label has five arguments. Never forward a spare R9.
        15 if matches!(raw, [0x5356_4d41, 0, 0x1_8000_4000, 0x8000, 0x6000_89c6, _]) => {
            Some([raw[0], raw[1], raw[2], raw[3], raw[4], 0])
        }
        // Only the three inputs of the linker's read-only RELRO request.
        16 if matches!(raw, [0x6018_0000, 0xa000, 1, ..]) => {
            Some([raw[0], raw[1], raw[2], 0, 0, 0])
        }
        // Only the five initialized arguments naming Bionic's BSS.
        17 if matches!(raw, [0x5356_4d41, 0, 0x6018_d000, 0x1c000, 0x6000_d478, _]) => {
            Some([raw[0], raw[1], raw[2], raw[3], raw[4], 0])
        }
        // Bionic asks for read-only access to four pages within its BSS.
        18 if matches!(raw, [0x6019_8000, 0x4000, 1, ..]) => {
            Some([raw[0], raw[1], raw[2], 0, 0, 0])
        }
        _ => None,
    }
}

pub(super) fn argument_count(sequence: u64) -> u64 {
    match sequence {
        11 => 1,
        12 => 6,
        13 | 16 | 18 => 3,
        14 => 2,
        15 | 17 => 5,
        _ => unreachable!(),
    }
}

pub(super) fn frame(words: &[u64; 22], sequence: u64) -> [u64; 22] {
    // linux_loader_reply::frame_words order. Include RAX, RCX, RDI, R11,
    // the trap metadata and the hardware return frame.
    let mut public = [0; 22];
    for i in [0, 2, 6, 10, 15, 16, 17, 18, 19, 20, 21] {
        public[i] = words[i];
    }
    // Remaining syscall arguments in order after RDI.
    for index in [5, 3, 9, 7, 8]
        .into_iter()
        .take(argument_count(sequence) as usize - 1)
    {
        public[index] = words[index];
    }
    public
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_argument_evidence_excludes_all_unrelated_registers() {
        let original = core::array::from_fn(|i| i as u64 + 1);
        let copy = frame(&original, 11);
        assert_eq!(
            copy,
            [
                1, 0, 3, 0, 0, 0, 7, 0, 0, 0, 11, 0, 0, 0, 0, 16, 17, 18, 19, 20, 21, 22
            ]
        );
        assert_eq!(arguments(11, [7; 6]), Some([7, 0, 0, 0, 0, 0]));
    }

    #[test]
    fn protection_query_masks_scratch_and_checks_the_exact_subrange() {
        let raw = [0x1_8000_0000, 0x4000, 0, 11, 22, 33];
        assert_eq!(arguments(13, raw), Some([raw[0], raw[1], 0, 0, 0, 0]));
        for index in 0..3 {
            let mut different = raw;
            different[index] ^= 1;
            assert_eq!(arguments(13, different), None);
        }
        let original = core::array::from_fn(|i| i as u64 + 1);
        assert_eq!(
            frame(&original, 13),
            [
                1, 0, 3, 4, 0, 6, 7, 0, 0, 0, 11, 0, 0, 0, 0, 16, 17, 18, 19, 20, 21, 22
            ]
        );
        assert_eq!(arguments(14, raw), None);
    }

    #[test]
    fn alternate_stack_projection_checks_both_pointers_and_hides_all_scratch() {
        let input = [0x7fff_0000_e930, 0, 0x22, 0x33, 0x44, 0x55];
        assert_eq!(arguments(14, input), Some([input[0], 0, 0, 0, 0, 0]));
        for i in 0..2 {
            for bit in 0..64 {
                let mut changed = input;
                changed[i] ^= 1 << bit;
                assert_eq!(arguments(14, changed), None);
            }
        }
        assert_eq!(argument_count(14), 2);
        let words = core::array::from_fn(|i| i as u64 + 1);
        assert_eq!(
            frame(&words, 14),
            [
                1, 0, 3, 0, 0, 6, 7, 0, 0, 0, 11, 0, 0, 0, 0, 16, 17, 18, 19, 20, 21, 22
            ]
        );
        assert_eq!(arguments(15, input), None);
    }

    #[test]
    fn stack_label_exposes_exactly_five_checked_arguments() {
        let mut raw = [0x5356_4d41, 0, 0x1_8000_4000, 0x8000, 0x6000_89c6, u64::MAX];
        let projected = arguments(15, raw).unwrap();
        raw[5] = 0;
        assert_eq!(projected, raw);
        for index in 0..5 {
            let mut changed = raw;
            changed[index] ^= 1;
            assert_eq!(arguments(15, changed), None);
        }
        let words = core::array::from_fn(|i| i as u64 + 1);
        assert_eq!(
            frame(&words, 15),
            [
                1, 0, 3, 4, 0, 6, 7, 8, 0, 10, 11, 0, 0, 0, 0, 16, 17, 18, 19, 20, 21, 22
            ]
        );
        assert_eq!(arguments(16, raw), None);
    }

    #[test]
    fn relro_hold_exposes_only_the_exact_read_only_request() {
        let raw = [0x6018_0000, 0xa000, 1, 11, 22, 33];
        assert_eq!(arguments(16, raw), Some([raw[0], raw[1], 1, 0, 0, 0]));
        for i in 0..3 {
            for bit in 0..64 {
                let mut changed = raw;
                changed[i] ^= 1 << bit;
                assert_eq!(arguments(16, changed), None);
            }
        }
        assert_eq!(arguments(13, raw), None);
        assert_eq!(arguments(17, raw), None);
        let words = core::array::from_fn(|i| i as u64 + 1);
        assert_eq!(frame(&words, 16), frame(&words, 13));
    }

    #[test]
    fn bss_name_projection_masks_the_unused_register_and_pins_all_inputs() {
        let input = [0x5356_4d41, 0, 0x6018_d000, 0x1c000, 0x6000_d478, u64::MAX];
        let mut expected = input;
        expected[5] = 0;
        assert_eq!(arguments(17, input), Some(expected));
        for index in 0..5 {
            for bit in 0..64 {
                let mut changed = input;
                changed[index] ^= 1 << bit;
                assert_eq!(arguments(17, changed), None);
            }
        }
        assert_eq!(arguments(15, input), None);
        assert_eq!(arguments(18, input), None);
        let words = core::array::from_fn(|i| i as u64 + 1);
        assert_eq!(frame(&words, 17), frame(&words, 15));
    }

    #[test]
    fn held_bss_protection_is_distinct_from_relro_and_hides_scratch() {
        let raw = [0x6019_8000, 0x4000, 1, 9, 8, 7];
        assert_eq!(arguments(18, raw), Some([raw[0], raw[1], 1, 0, 0, 0]));
        assert_eq!(arguments(16, raw), None);
        for i in 0..3 {
            for bit in 0..64 {
                let mut changed = raw;
                changed[i] ^= 1 << bit;
                assert_eq!(arguments(18, changed), None);
            }
        }
        let original = core::array::from_fn(|i| i as u64 + 1);
        assert_eq!(frame(&original, 18), frame(&original, 16));
    }

    #[test]
    fn later_frame_discloses_only_the_exact_six_inputs_and_hardware_state() {
        let input = [0, 0xc000, 3, 0x22, 0xffff_ffff, 0];
        assert_eq!(arguments(12, input), Some(input));
        assert_eq!(arguments(13, input), None);
        for i in 0..6 {
            let mut changed = input;
            changed[i] ^= 1 << 32;
            assert_eq!(arguments(12, changed), None);
        }
        let original = core::array::from_fn(|i| i as u64 + 1);
        assert_eq!(
            frame(&original, 12),
            [
                1, 0, 3, 4, 0, 6, 7, 8, 9, 10, 11, 0, 0, 0, 0, 16, 17, 18, 19, 20, 21, 22
            ]
        );
    }
}
