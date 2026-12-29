//! Library callers from ADRs 0274–0277. Both writes enter the same stub.
//! The saved return PC and caller-owned words distinguish the call sites.
#![forbid(unsafe_code)]
// Discovery checks a stable shim frame instead of compiler-specific C locals.
#![cfg_attr(feature = "darwin_discovery_test", allow(dead_code))]

use super::scheduler_test::scheduler_frame;
use super::{darwin_application_fixture::pagezero_limit, darwin_mapping::darwin_stack_top};
#[cfg(not(feature = "darwin_dynamic_test"))]
use sha2::{Digest, Sha256};

const c_caller: bool = cfg!(feature = "darwin_c_test");
const startup: bool = cfg!(feature = "darwin_startup_test");
const dynamic: bool = cfg!(feature = "darwin_dynamic_test");
#[cfg(feature = "darwin_dynamic_test")]
#[cfg(any(test, not(feature = "darwin_discovery_test")))]
pub(super) use super::darwin_dynamic_fixture::fixture_size;
#[cfg(not(feature = "darwin_dynamic_test"))]
pub(super) const fixture_size: usize = if c_caller { 1025 } else { 768 };
pub(super) const message_address: u64 = pagezero_limit
    + if startup {
        0x4de
    } else if dynamic {
        0x482
    } else if c_caller {
        0x3f6
    } else {
        0x230
    };
pub(super) const refused_return: u64 = write_return;
pub(super) const write_return: u64 = pagezero_limit
    + if startup {
        0x338d
    } else if dynamic {
        0x3225
    } else if c_caller {
        0x374
    } else {
        0x255
    };
pub(super) const exit_return: u64 = pagezero_limit
    + if startup {
        0x33bd
    } else if dynamic {
        0x3255
    } else if c_caller {
        0x3a4
    } else {
        0x286
    };
pub(super) const exit_source: u64 = 0;
pub(super) const frame_bytes: usize = if c_caller { 88 } else { 40 };
pub(super) const trap_stack: u64 = darwin_stack_top - frame_bytes as u64;
const errno_address: u64 = darwin_stack_top - 16;

// Independent of the host build. Covers caller, message, bindings, Ny
// machine code and every byte between the entry and the end of __TEXT.
#[cfg(all(feature = "darwin_c_test", not(feature = "darwin_dynamic_test")))]
const payload_sha256: [u8; 32] = [
    0x90, 0x02, 0xee, 0x7c, 0xde, 0x95, 0xdf, 0x1e, 0xdd, 0xd0, 0x5b, 0x84, 0xac, 0xe5, 0xb2, 0x71,
    0x85, 0x4f, 0x66, 0xf8, 0x92, 0x6a, 0xb5, 0x9c, 0x4c, 0x93, 0xa0, 0xcd, 0x7a, 0xb9, 0xbf, 0x16,
];
#[cfg(not(feature = "darwin_c_test"))]
const payload_sha256: [u8; 32] = [
    0x30, 0x68, 0x2c, 0x43, 0x7f, 0x0d, 0xf1, 0x8f, 0x7d, 0x12, 0x0d, 0x32, 0x06, 0xef, 0x4e, 0xbf,
    0x8a, 0x83, 0x8b, 0xf3, 0x19, 0xe2, 0xb3, 0x3c, 0x67, 0x7f, 0x18, 0x47, 0xc3, 0x16, 0xb3, 0x3b,
];

#[cfg(not(feature = "darwin_dynamic_test"))]
pub(super) fn matches_payload(code: &[u8]) -> bool {
    code.len() == fixture_size - 0x168 && <[u8; 32]>::from(Sha256::digest(code)) == payload_sha256
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct observation {
    pub address: u64,
    pub errno: u32,
    pub result: u64,
    #[cfg(feature = "darwin_startup_test")]
    pub marker: u64,
}

pub(super) fn observe(
    call: usize,
    frame: &[u8; frame_bytes],
    _registers: &scheduler_frame,
) -> Option<observation> {
    let returns = if startup {
        [0x46b, 0x49b, 0x4cc]
    } else if dynamic {
        [0x40e, 0x43e, 0x46f]
    } else if c_caller {
        [0x2fe, 0x32e, 0x35f]
    } else {
        [0x19a, 0x1cc, 0x1f8]
    };
    let pc = *returns.get(call)?;
    let (prior, errno) = [(0, 0), (u64::MAX, 9), (10, 9)][call];
    let mut words = [0; frame_bytes / 8];
    for (word, bytes) in words.iter_mut().zip(frame.chunks_exact(8)) {
        *word = u64::from_le_bytes(bytes.try_into().ok()?);
    }
    #[cfg(not(feature = "darwin_c_test"))]
    let [resume, result, address, guarded, spare] = words;
    #[cfg(feature = "darwin_c_test")]
    let (resume, result, address, guarded, spare) = {
        // The reviewed C prologue saves RBP, R14 and RBX above its two
        // locals. The live R14 points to errno. The volatile result is at
        // RBP - 24. Only the entry shim may return to the terminal UD2.
        let [
            resume,
            0,
            result,
            0,
            0,
            0,
            continuation,
            0,
            0,
            guarded,
            spare,
        ] = words
        else {
            return None;
        };
        if _registers.frame_pointer != darwin_stack_top - 48
            || continuation
                != super::darwin_application_fixture::entry_rip + if startup { 0x36 } else { 17 }
            || (startup && (_registers.register_12 != 0 || _registers.register_13 != 0))
        {
            return None;
        }
        (resume, result, _registers.register_14, guarded, spare)
    };
    (resume == pagezero_limit + pc
        && result == prior
        && address == errno_address
        && guarded == (0x1357_9bdf_0000_0000 | errno)
        && spare == if startup { 0x626f_756e_6400_0002 } else { 0 })
    .then_some(observation {
        address,
        result,
        errno: guarded as u32,
        #[cfg(feature = "darwin_startup_test")]
        marker: spare,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "darwin_c_test")]
    #[test]
    fn c_stack_result_is_bound_to_the_original_frame_and_errno_pointer() {
        let mut regs = scheduler_frame::initial(write_return);
        regs.frame_pointer = darwin_stack_top - 48;
        regs.register_14 = errno_address;
        let delta = if startup {
            0x16d
        } else if dynamic {
            0x110
        } else {
            0
        };
        for (call, resume, result, errno) in [
            (0, 0x1_0000_02fe_u64, 0, 0),
            (1, 0x1_0000_032e, u64::MAX, 9),
            (2, 0x1_0000_035f, 10, 9),
        ] {
            let mut frame = [0; frame_bytes];
            let words = [
                resume + delta,
                0,
                result,
                0,
                0,
                0,
                0x1_0000_02c1 + delta,
                0,
                0,
                0x1357_9bdf_0000_0000 | errno,
                if startup { 0x626f_756e_6400_0002 } else { 0 },
            ];
            for (bytes, word) in frame.chunks_exact_mut(8).zip(words) {
                bytes.copy_from_slice(&word.to_le_bytes());
            }
            assert_eq!(
                observe(call, &frame, &regs),
                Some(observation {
                    address: errno_address,
                    result,
                    errno: errno as u32,
                    #[cfg(feature = "darwin_startup_test")]
                    marker: 0x626f_756e_6400_0002,
                })
            );
            for bad in [
                #[cfg(feature = "darwin_startup_test")]
                scheduler_frame {
                    register_12: 0x1_0000_6386,
                    ..regs
                },
                #[cfg(feature = "darwin_startup_test")]
                scheduler_frame {
                    register_13: 0x1_0000_33bf,
                    ..regs
                },
                scheduler_frame {
                    frame_pointer: regs.frame_pointer + 8,
                    ..regs
                },
                scheduler_frame {
                    register_14: regs.register_14 & 0xffff_ffff,
                    ..regs
                },
            ] {
                assert_eq!(observe(call, &frame, &bad), None);
            }
            for wrong in 0..4 {
                if wrong != call {
                    assert_eq!(observe(wrong, &frame, &regs), None);
                }
            }
            for index in 0..frame_bytes {
                frame[index] ^= 1;
                assert_eq!(
                    observe(call, &frame, &regs),
                    None,
                    "call {call}, byte {index}"
                );
                frame[index] ^= 1;
            }
        }
    }

    #[cfg(not(feature = "darwin_c_test"))]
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
                observe(call, &frame, &scheduler_frame::initial(0)),
                Some(observation {
                    address: errno_address,
                    result,
                    errno: errno as u32
                })
            );
            for wrong in 0..4 {
                if wrong != call {
                    assert_eq!(observe(wrong, &frame, &scheduler_frame::initial(0)), None);
                }
            }
            for index in 0..frame_bytes {
                frame[index] ^= 1;
                assert_eq!(
                    observe(call, &frame, &scheduler_frame::initial(0)),
                    None,
                    "call {call}, byte {index}"
                );
                frame[index] ^= 1;
            }
        }
    }
}
