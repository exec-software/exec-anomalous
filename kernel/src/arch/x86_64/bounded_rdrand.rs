//! Bounded draws from the current x86-64 processor. The CPU and, when
//! present, VMM supply the bytes. Callers retain all admission policy.

const attempts_per_word: usize = 10;

// Clear the caller's private buffer, even when no later Rust read observes it.
pub(super) fn erase(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: Each pointer is an exclusive, live byte of this buffer.
        unsafe { core::ptr::write_volatile(byte, 0) }
    }
}

fn fill<const N: usize>(bytes: &mut [u8; N], mut draw: impl FnMut() -> Option<u64>) -> bool {
    const { assert!(N != 0 && N.is_multiple_of(8)) };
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
pub(super) fn acquire<const N: usize>(bytes: &mut [u8; N]) -> bool {
    use core::arch::x86_64::{__cpuid, _rdrand64_step};
    if __cpuid(0).eax < 1 || __cpuid(1).ecx & (1 << 30) == 0 {
        erase(bytes);
        return false;
    }
    fill(bytes, || {
        let mut word = 0;
        // SAFETY: CPUID reports RDRAND on this processor. Consume the word
        // only when the instruction reports success, including a valid zero.
        let valid = unsafe { _rdrand64_step(&mut word) };
        (valid == 1).then_some(word)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_word_can_succeed_on_its_last_try() {
        let mut bytes = [0xa5; 40];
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
        assert_eq!(bytes, [0; 40]);
    }

    #[test]
    fn exhaustion_at_any_word_discards_the_entire_draw() {
        for completed in 0..5 {
            let mut bytes = [0xa5; 40];
            let mut tries = 0;
            assert!(!fill(&mut bytes, || {
                tries += 1;
                (tries <= completed).then_some(u64::MAX)
            }));
            assert_eq!(tries, completed + attempts_per_word);
            assert_eq!(bytes, [0; 40]);
        }
    }
}
