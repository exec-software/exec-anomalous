//! The pinned x86-64 interpreter protects relocated pages in libc and
//! the main executable. The native owner must verify the live mapping.

use crate::invocation;

const base: u64 = 0x1_0020_0000;
const length: u64 = 0x4000;
const executable_base: u64 = 0x4000_5000;
const executable_length: u64 = 4096;
const prot_read: u64 = 1;

/// Only this loader's read-only request follows its acknowledged rseq probe.
pub fn protect_readonly(request: invocation, acknowledged: u64) -> Option<u64> {
    protect(request, acknowledged, 22, base, length)
}

/// The main executable's first data page follows the libc protection change.
pub fn protect_executable(request: invocation, acknowledged: u64) -> Option<u64> {
    protect(
        request,
        acknowledged,
        23,
        executable_base,
        executable_length,
    )
}

fn protect(
    request: invocation,
    acknowledged: u64,
    sequence: u64,
    start: u64,
    bytes: u64,
) -> Option<u64> {
    let [address, size, protection, ..] = request.arguments();
    (request.sequence() == sequence
        && acknowledged == sequence - 1
        && request.number() == 10
        && address == start
        && size == bytes
        && protection == prot_read)
        .then_some(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    const pinned: [u64; 6] = [0x1_0020_0000, 16384, 1, 0x6003_9aa0, 0x6003_9aa0, 0];

    const executable: [u64; 6] = [
        0x4000_5000,
        4096,
        1,
        0x6003_92e0,
        0x6003_92e0,
        0x1_0003_b9c0,
    ];

    #[test]
    fn executable_protection_follows_libc_and_ignores_unused_registers() {
        for args in [executable, [0x4000_5000, 4096, 1, u64::MAX, 0, 7]] {
            let request = invocation::new(23, 10, args).unwrap();
            assert_eq!(protect_executable(request, 22), Some(0x4000_5000));
            assert_eq!(protect_readonly(request, 22), None);
        }
        assert_eq!(
            protect_executable(invocation::new(23, 10, pinned).unwrap(), 22),
            None
        );
        #[cfg(feature = "source-mapping")]
        assert_eq!(executable_length, crate::source_mapping::page_size);
    }

    #[test]
    fn executable_protection_requires_the_exact_request_and_history() {
        for (sequence, number, acknowledged) in [
            (22, 10, 21),
            (24, 10, 23),
            ((1 << 32) | 23, 10, 22),
            (23, 9, 22),
            (23, (1 << 32) | 10, 22),
            (23, 10, 21),
            (23, 10, 23),
            (23, 10, (1 << 32) | 22),
        ] {
            let request = invocation::new(sequence, number, executable).unwrap();
            assert_eq!(protect_executable(request, acknowledged), None);
        }
        for (index, value) in [
            (0, 0x4000_4000),
            (0, 0x4000_5001),
            (0, 0x4000_6000),
            (0, 0x1_4000_5000),
            (1, 0),
            (1, 4095),
            (1, 4097),
            (1, 8192),
            (1, (1 << 32) | 4096),
            (2, 0),
            (2, 3),
            (2, 5),
            (2, (1 << 32) | 1),
        ] {
            let mut args = executable;
            args[index] = value;
            let request = invocation::new(23, 10, args).unwrap();
            assert_eq!(protect_executable(request, 22), None);
        }
    }

    #[test]
    fn accepts_the_measured_range_and_ignores_unused_registers() {
        for args in [pinned, [base, length, 1, u64::MAX, 0, 7]] {
            let request = invocation::new(22, 10, args).unwrap();
            assert_eq!(protect_readonly(request, 21), Some(base));
        }
        #[cfg(feature = "source-mapping")]
        assert_eq!(length, crate::readonly_stage::readonly_bytes);
    }

    #[test]
    fn refuses_other_operations_and_incomplete_history() {
        for (sequence, number, acknowledged) in [
            (21, 10, 21),
            (23, 10, 21),
            ((1 << 32) | 22, 10, 21),
            (22, 9, 21),
            (22, (1 << 32) | 10, 21),
            (22, 10, 20),
            (22, 10, 22),
            (22, 10, (1 << 32) | 21),
        ] {
            let request = invocation::new(sequence, number, pinned).unwrap();
            assert_eq!(protect_readonly(request, acknowledged), None);
        }
    }

    #[test]
    fn checks_the_full_address_length_and_protection() {
        for (index, value) in [
            (0, 0),
            (0, 0x20_0000),
            (0, base - 4096),
            (0, base + 8192),
            (0, base + 1),
            (1, 0),
            (1, length - 1),
            (1, length + 1),
            (1, 6 * 4096),
            (1, (1 << 32) | length),
            (2, 0),
            (2, 3),
            (2, 5),
            (2, (1 << 32) | 1),
        ] {
            let mut args = pinned;
            args[index] = value;
            let request = invocation::new(22, 10, args).unwrap();
            assert_eq!(protect_readonly(request, 21), None);
        }
    }
}
