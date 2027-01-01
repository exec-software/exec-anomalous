//! One bounded draw for the x86-64 Android linker test. The VMM supplies
//! the guest CPU. This is neither an entropy pool nor a statement of quality
//! about a particular CPU, emulator or host.
#[cfg(not(test))]
use crate::arch::x86_64::bounded_rdrand;
#[cfg(not(test))]
pub(super) use crate::arch::x86_64::bounded_rdrand::erase;
use crate::arch::x86_64::linux_loader_reply::stack_output_at_offset;
use anomalous_veil_protocol::entropy_stage::entropy_bytes;

#[cfg(not(test))]
pub(super) const width: usize = entropy_bytes as usize;

pub(super) fn admits(start: u64, end: u64, rsp: u64, address: u64, length: u64) -> bool {
    length == entropy_bytes
        && end
            .checked_sub(start)
            .is_some_and(|size| stack_output_at_offset(start, size, rsp, address, length, 0x88))
}

#[cfg(not(test))]
pub(super) fn acquire(bytes: &mut [u8; width]) -> bool {
    bounded_rdrand::acquire(bytes)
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
}
