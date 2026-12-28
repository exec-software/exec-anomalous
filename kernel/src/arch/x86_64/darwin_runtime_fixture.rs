//! Static library proof from ADR 0274. Both writes enter the same stub.
//! The saved return PC and caller-owned words distinguish the call sites.
#![forbid(unsafe_code)]

use super::{darwin_application_fixture::pagezero_limit, darwin_mapping::darwin_stack_top};
use sha2::{Digest, Sha256};

pub(super) const fixture_size: usize = 768;
pub(super) const message_address: u64 = pagezero_limit + 0x230;
pub(super) const refused_return: u64 = write_return;
pub(super) const write_return: u64 = pagezero_limit + 0x255;
pub(super) const exit_return: u64 = pagezero_limit + 0x286;
pub(super) const exit_source: u64 = 0;
pub(super) const frame_bytes: usize = 40;
pub(super) const trap_stack: u64 = darwin_stack_top - frame_bytes as u64;
const errno_address: u64 = darwin_stack_top - 16;

// Independent of the host build. Covers caller, message, bindings, Ny
// machine code and every byte between the entry and the end of __TEXT.
const payload_sha256: [u8; 32] = [
    0x30, 0x68, 0x2c, 0x43, 0x7f, 0x0d, 0xf1, 0x8f, 0x7d, 0x12, 0x0d, 0x32, 0x06, 0xef, 0x4e, 0xbf,
    0x8a, 0x83, 0x8b, 0xf3, 0x19, 0xe2, 0xb3, 0x3c, 0x67, 0x7f, 0x18, 0x47, 0xc3, 0x16, 0xb3, 0x3b,
];

pub(super) fn matches_payload(code: &[u8]) -> bool {
    code.len() == fixture_size - 0x168 && <[u8; 32]>::from(Sha256::digest(code)) == payload_sha256
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct observation {
    pub address: u64,
    pub errno: u32,
    pub result: u64,
}

pub(super) fn observe(call: usize, frame: &[u8; frame_bytes]) -> Option<observation> {
    let (pc, prior, errno) = match call {
        0 => (0x19a, 0, 0),
        1 => (0x1cc, u64::MAX, 9),
        2 => (0x1f8, 10, 9),
        _ => return None,
    };
    let mut words = [0; 5];
    for (word, bytes) in words.iter_mut().zip(frame.chunks_exact(8)) {
        *word = u64::from_le_bytes(bytes.try_into().ok()?);
    }
    let [resume, result, address, guarded, spare] = words;
    (resume == pagezero_limit + pc
        && result == prior
        && address == errno_address
        && guarded == 0x1357_9bdf_0000_0000 | errno
        && spare == 0)
        .then_some(observation {
            address,
            result,
            errno: guarded as u32,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stack_byte_and_the_order_of_calls_matter() {
        for (call, resume, result, errno) in [
            (0, 0x1_0000_019a_u64, 0, 0),
            (1, 0x1_0000_01cc, u64::MAX, 9),
            (2, 0x1_0000_01f8, 10, 9),
        ] {
            let mut frame = [0; frame_bytes];
            let words = [
                resume,
                result,
                0x7ffe_ffef_fff0,
                0x1357_9bdf_0000_0000 | errno,
                0,
            ];
            for (bytes, word) in frame.chunks_exact_mut(8).zip(words) {
                bytes.copy_from_slice(&word.to_le_bytes());
            }
            assert_eq!(
                observe(call, &frame),
                Some(observation {
                    address: errno_address,
                    result,
                    errno: errno as u32
                })
            );
            for wrong in 0..4 {
                if wrong != call {
                    assert_eq!(observe(wrong, &frame), None);
                }
            }
            for index in 0..frame_bytes {
                frame[index] ^= 1;
                assert_eq!(observe(call, &frame), None, "call {call}, byte {index}");
                frame[index] ^= 1;
            }
        }
    }
}
