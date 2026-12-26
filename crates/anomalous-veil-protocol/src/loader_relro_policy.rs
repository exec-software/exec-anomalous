//! The pinned x86-64 interpreter protects relocated pages in libc, the main
//! executable, then itself. The native owner must verify each live mapping.

use crate::invocation;

const base: u64 = 0x1_0020_0000;
const length: u64 = 0x4000;
const executable_base: u64 = 0x4000_5000;
const echo_executable_base: u64 = 0x4000_8000;
const cat_executable_base: u64 = 0x4000_9000;
const executable_length: u64 = 4096;
const interpreter_base: u64 = 0x6003_6000;
const interpreter_length: u64 = 8192;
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

/// The independently pinned echo image has three additional pages before
/// its data segment. Its policy admits only that image's relocation page.
pub fn protect_echo_executable(request: invocation, acknowledged: u64) -> Option<u64> {
    protect(
        request,
        acknowledged,
        23,
        echo_executable_base,
        executable_length,
    )
}

/// Only the pinned cat image has its relocation page at this address.
pub fn protect_cat_executable(request: invocation, acknowledged: u64) -> Option<u64> {
    protect(
        request,
        acknowledged,
        23,
        cat_executable_base,
        executable_length,
    )
}

/// The interpreter seals its own two pages after the main executable.
pub fn protect_interpreter(request: invocation, acknowledged: u64) -> Option<u64> {
    protect(
        request,
        acknowledged,
        24,
        interpreter_base,
        interpreter_length,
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

    const interpreter: [u64; 6] = [0x6003_6000, 8192, 1, 0x6003_8ab0, 0x6003_8ab0, 0];

    #[test]
    fn interpreter_protection_follows_the_executable_and_ignores_unused_registers() {
        for args in [interpreter, [0x6003_6000, 8192, 1, u64::MAX, 0, 7]] {
            let request = invocation::new(24, 10, args).unwrap();
            assert_eq!(protect_interpreter(request, 23), Some(0x6003_6000));
            assert_eq!(protect_executable(request, 23), None);
            assert_eq!(protect_readonly(request, 23), None);
        }
        for args in [pinned, executable] {
            let request = invocation::new(24, 10, args).unwrap();
            assert_eq!(protect_interpreter(request, 23), None);
        }
        #[cfg(feature = "source-mapping")]
        assert_eq!(interpreter_length, 2 * crate::source_mapping::page_size);
    }

    #[test]
    fn interpreter_protection_requires_the_exact_request_and_history() {
        for (sequence, number, acknowledged) in [
            (23, 10, 22),
            (25, 10, 24),
            ((1 << 32) | 24, 10, 23),
            (24, 9, 23),
            (24, (1 << 32) | 10, 23),
            (24, 10, 22),
            (24, 10, 24),
            (24, 10, (1 << 32) | 23),
        ] {
            let request = invocation::new(sequence, number, interpreter).unwrap();
            assert_eq!(protect_interpreter(request, acknowledged), None);
        }
        for (index, value) in [
            (0, 0x6003_5000),
            (0, 0x6003_6001),
            (0, 0x6003_7000),
            (0, 0x6003_8000),
            (0, 0x1_6003_6000),
            (1, 0),
            (1, 4096),
            (1, 8191),
            (1, 8193),
            (1, 12288),
            (1, (1 << 32) | 8192),
            (2, 0),
            (2, 3),
            (2, 5),
            (2, (1 << 32) | 1),
        ] {
            let mut args = interpreter;
            args[index] = value;
            let request = invocation::new(24, 10, args).unwrap();
            assert_eq!(protect_interpreter(request, 23), None);
        }
    }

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
    fn only_the_echo_profile_can_protect_its_own_relocation_page() {
        let mut echo = executable;
        echo[0] = 0x4000_8000;
        for args in [echo, [echo[0], 4096, 1, u64::MAX, 0, 7]] {
            let request = invocation::new(23, 10, args).unwrap();
            assert_eq!(protect_echo_executable(request, 22), Some(echo[0]));
            assert_eq!(protect_executable(request, 22), None);
        }
        let original = invocation::new(23, 10, executable).unwrap();
        assert_eq!(protect_echo_executable(original, 22), None);
        for (sequence, number, acknowledged) in [(24, 10, 23), (23, 10, 21), (23, 9, 22)] {
            let request = invocation::new(sequence, number, echo).unwrap();
            assert_eq!(protect_echo_executable(request, acknowledged), None);
        }
        for (index, value) in [
            (0, echo[0] - 4096),
            (0, echo[0] + 4096),
            (0, echo[0] + 1),
            (0, echo[0] | (1 << 32)),
            (1, 8192),
            (2, 3),
        ] {
            let mut args = echo;
            args[index] = value;
            let request = invocation::new(23, 10, args).unwrap();
            assert_eq!(protect_echo_executable(request, 22), None);
        }
    }

    #[test]
    fn cat_protects_only_its_own_page_after_the_libc_reply() {
        let mut cat = executable;
        cat[0] = 0x4000_9000;
        for args in [cat, [cat[0], 4096, 1, u64::MAX, 3, 7]] {
            let request = invocation::new(23, 10, args).unwrap();
            assert_eq!(protect_cat_executable(request, 22), Some(cat[0]));
            assert_eq!(protect_executable(request, 22), None);
            assert_eq!(protect_echo_executable(request, 22), None);
        }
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
            let request = invocation::new(sequence, number, cat).unwrap();
            assert_eq!(protect_cat_executable(request, acknowledged), None);
        }
        for (index, value) in [
            (0, 0x4000_5000),
            (0, 0x4000_8000),
            (0, 0x4000_a000),
            (0, 0x4000_9001),
            (0, 0x1_4000_9000),
            (1, 4095),
            (1, 8192),
            (1, (1 << 32) | 4096),
            (2, 3),
            (2, (1 << 32) | 1),
        ] {
            let mut args = cat;
            args[index] = value;
            let request = invocation::new(23, 10, args).unwrap();
            assert_eq!(protect_cat_executable(request, 22), None);
        }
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
