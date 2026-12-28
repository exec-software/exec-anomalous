//! One bounded draw for the x86-64 Android linker test. The VMM supplies
//! the guest CPU. This is neither an entropy pool nor a statement of quality
//! about a particular CPU, emulator or host.
use crate::arch::x86_64::linux_loader_reply::stack_output_at_offset;
use anomalous_veil_protocol::entropy_stage::entropy_bytes;

pub(super) const width: usize = entropy_bytes as usize;
const attempts_per_word: usize = 10;

pub(super) fn admits(start: u64, end: u64, rsp: u64, address: u64, length: u64) -> bool {
    length == entropy_bytes
        && end
            .checked_sub(start)
            .is_some_and(|size| stack_output_at_offset(start, size, rsp, address, length, 0x88))
}

// Explicitly erase the two private buffers even when no later Rust read
// observes them. No claim is made about compiler temporaries or registers.
pub(super) fn erase(bytes: &mut [u8; width]) {
    for byte in bytes {
        // SAFETY: Each pointer is an exclusive, live byte of this buffer.
        unsafe { core::ptr::write_volatile(byte, 0) }
    }
}

fn fill(bytes: &mut [u8; width], mut draw: impl FnMut() -> Option<u64>) -> bool {
    for slot in bytes.as_chunks_mut::<8>().0 {
        let Some(word) = (0..attempts_per_word).find_map(|_| draw()) else {
            erase(bytes);
            return false;
        };
        *slot = word.to_le_bytes();
    }
    true
}

#[cfg(not(test))]
pub(super) fn acquire(bytes: &mut [u8; width]) -> bool {
    use core::arch::x86_64::{__cpuid, _rdrand64_step};
    if __cpuid(0).eax < 1 || __cpuid(1).ecx & (1 << 30) == 0 {
        erase(bytes);
        return false;
    }
    fill(bytes, || {
        let mut word = 0;
        // SAFETY: CPUID reports RDRAND on this BSP. Consume the word only
        // when the instruction reports success, including a valid zero.
        let valid = unsafe { _rdrand64_step(&mut word) };
        (valid == 1).then_some(word)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_stack_slot_fits() {
        assert!(admits(0x1000, 0x2000, 0x1f50, 0x1fd8, 40));
        assert!(!admits(0x1000, 0x1fff, 0x1f50, 0x1fd8, 40));
        assert!(!admits(0x1000, 0x2000, 0x1f50, 0x1fd7, 40));
        assert!(!admits(0x1000, 0x2000, 0x1f50, 0x1fd8, 39));
        assert!(!admits(0x2000, 0x1000, 0x1f50, 0x1fd8, 40));
        assert!(!admits(0, u64::MAX, u64::MAX - 7, 0x80, 40));
    }

    #[test]
    fn each_word_can_succeed_on_its_last_try() {
        let mut bytes = [0xa5; width];
        let mut tries = 0;
        assert!(fill(&mut bytes, || {
            let word = tries / attempts_per_word;
            tries += 1;
            tries
                .is_multiple_of(attempts_per_word)
                .then_some(word as u64)
        }));
        assert_eq!(tries, 5 * attempts_per_word);
        assert_eq!(
            bytes.as_chunks::<8>().0,
            [0, 1, 2, 3, 4].map(u64::to_le_bytes)
        );
        erase(&mut bytes);
        assert_eq!(bytes, [0; width]);
    }

    #[test]
    fn exhaustion_at_any_word_discards_the_entire_draw() {
        for completed in 0..5 {
            let mut bytes = [0xa5; width];
            let mut tries = 0;
            assert!(!fill(&mut bytes, || {
                tries += 1;
                (tries <= completed).then_some(u64::MAX)
            }));
            assert_eq!(tries, completed + attempts_per_word);
            assert_eq!(bytes, [0; width]);
        }
    }
}
