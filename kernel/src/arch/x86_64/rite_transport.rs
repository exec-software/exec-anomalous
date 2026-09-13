//! Fixed, allocation-free transport for native x86-64 rite mailboxes.
//!
//! Wire values are decoded and encoded explicitly as little-endian bytes. Raw
//! mailbox access remains unsafe because numeric range checks cannot establish
//! that a physical alias is live, mapped, allocator-owned, or exclusive.

use anomalous_abi::{
    id_128, rite_call, rite_exit_payload, rite_operation, rite_payload_kind, rite_reply,
};
use core::mem;
use core::ptr;
use core::sync::atomic::{Ordering, compiler_fence};

use super::paging;
use crate::memory;

const page_size: usize = 4096;

pub(super) const call_size: usize = mem::size_of::<rite_call>();
pub(super) const reply_size: usize = mem::size_of::<rite_reply>();
pub(super) const transport_payload_limit: u32 = page_size as u32 - call_size as u32;

pub(super) type rite_scratch = [u8; page_size];

const _: () = {
    assert!(mem::size_of::<rite_exit_payload>() == 8);
    assert!(mem::offset_of!(rite_exit_payload, code) == 0);
    assert!(mem::offset_of!(rite_exit_payload, reserved) == 4);

    assert!(call_size == 40);
    assert!(mem::offset_of!(rite_call, header_size) == 0);
    assert!(mem::offset_of!(rite_call, operation) == 2);
    assert!(mem::offset_of!(rite_call, payload_kind) == 4);
    assert!(mem::offset_of!(rite_call, reserved) == 6);
    assert!(mem::offset_of!(rite_call, rights_present) == 8);
    assert!(mem::offset_of!(rite_call, payload_size) == 16);
    assert!(mem::offset_of!(rite_call, payload_limit) == 20);
    assert!(mem::offset_of!(rite_call, trace_id) == 24);

    assert!(reply_size == 40);
    assert!(mem::offset_of!(rite_reply, header_size) == 0);
    assert!(mem::offset_of!(rite_reply, status) == 2);
    assert!(mem::offset_of!(rite_reply, payload_kind) == 4);
    assert!(mem::offset_of!(rite_reply, reserved) == 6);
    assert!(mem::offset_of!(rite_reply, payload_size) == 8);
    assert!(mem::offset_of!(rite_reply, reserved_2) == 12);
    assert!(mem::offset_of!(rite_reply, sequence) == 16);
    assert!(mem::offset_of!(rite_reply, trace_id) == 24);

    assert!(transport_payload_limit == 4056);
    assert!(call_size + transport_payload_limit as usize == page_size);
};

/// Copy and decode one fixed rite-call prefix from a physical mailbox alias.
///
/// # Safety
///
/// `mailbox_alias` must name a live, identity-mapped, allocator-owned page that
/// remains readable and mutation-excluded for the complete volatile copy.
pub(super) unsafe fn read_call(mailbox_alias: u64) -> Result<rite_call, &'static str> {
    let mut bytes = [0_u8; call_size];
    // SAFETY: The caller provides the complete alias lifetime, mapping, and
    // exclusivity contract required by the raw copy.
    unsafe { read_mailbox_bytes(mailbox_alias, 0, &mut bytes) }?;
    Ok(decode_call_bytes(&bytes))
}

fn decode_call_bytes(bytes: &[u8; call_size]) -> rite_call {
    let mut trace = [0_u8; 16];
    trace.copy_from_slice(&bytes[24..40]);
    rite_call {
        header_size: u16::from_le_bytes([bytes[0], bytes[1]]),
        operation: rite_operation::from_raw(u16::from_le_bytes([bytes[2], bytes[3]])),
        payload_kind: rite_payload_kind::from_raw(u16::from_le_bytes([bytes[4], bytes[5]])),
        reserved: u16::from_le_bytes([bytes[6], bytes[7]]),
        rights_present: u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]),
        payload_size: u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
        payload_limit: u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]),
        trace_id: id_128::from_bytes(trace),
    }
}

/// Encode and copy one fixed rite reply to a physical mailbox alias.
///
/// # Safety
///
/// `mailbox_alias` must name a live, identity-mapped, allocator-owned page that
/// remains writable and mutation-excluded for the complete volatile copy.
pub(super) unsafe fn write_reply(
    mailbox_alias: u64,
    reply: rite_reply,
) -> Result<(), &'static str> {
    if !reply.has_supported_header() {
        return Err("rite_reply_header_invalid");
    }
    let bytes = encode_reply_bytes(reply);
    // SAFETY: The caller provides the complete alias lifetime, mapping, and
    // exclusivity contract required by the raw copy.
    unsafe { write_mailbox_bytes(mailbox_alias, 0, &bytes) }
}

fn encode_reply_bytes(reply: rite_reply) -> [u8; reply_size] {
    let mut bytes = [0_u8; reply_size];
    bytes[0..2].copy_from_slice(&reply.header_size.to_le_bytes());
    bytes[2..4].copy_from_slice(&reply.status.raw().to_le_bytes());
    bytes[4..6].copy_from_slice(&reply.payload_kind.raw().to_le_bytes());
    bytes[6..8].copy_from_slice(&reply.reserved.to_le_bytes());
    bytes[8..12].copy_from_slice(&reply.payload_size.to_le_bytes());
    bytes[12..16].copy_from_slice(&reply.reserved_2.to_le_bytes());
    bytes[16..24].copy_from_slice(&reply.sequence.to_le_bytes());
    bytes[24..40].copy_from_slice(&reply.trace_id.bytes);
    bytes
}

/// Copy an admitted rite body into fixed kernel-owned scratch storage.
///
/// # Safety
///
/// `mailbox_alias` must name a live, identity-mapped, allocator-owned page that
/// remains readable and mutation-excluded for the complete volatile copy. It
/// must be the physical alias of the mapping at `user_mailbox_address`.
pub(super) unsafe fn copy_admitted_body(
    mailbox_alias: u64,
    user_mailbox_address: u64,
    payload_size: u32,
    scratch: &mut rite_scratch,
    copy_count: &mut usize,
    bytes_copied: &mut usize,
) -> Result<(), &'static str> {
    if !scratch_is_zero(scratch) || !payload_span_fits(user_mailbox_address, payload_size) {
        return Err("rite_body_copy_preflight_failed");
    }
    let length = usize::try_from(payload_size).map_err(|_| "rite_body_size_invalid")?;
    // SAFETY: The caller provides the complete alias lifetime, mapping, and
    // exclusivity contract required by the raw copy.
    unsafe { read_mailbox_bytes(mailbox_alias, call_size, &mut scratch[..length]) }?;
    *copy_count = copy_count
        .checked_add(1)
        .ok_or("rite_body_copy_count_overflow")?;
    *bytes_copied = bytes_copied
        .checked_add(length)
        .ok_or("rite_body_byte_count_overflow")?;
    Ok(())
}

pub(super) fn payload_span_fits(user_mailbox_address: u64, payload_size: u32) -> bool {
    let Ok(length) = usize::try_from(payload_size) else {
        return false;
    };
    let Some(end) = call_size.checked_add(length) else {
        return false;
    };
    let Some(virtual_end) = user_mailbox_address.checked_add(end as u64) else {
        return false;
    };
    let Some(mailbox_end) = user_mailbox_address.checked_add(page_size as u64) else {
        return false;
    };
    end <= page_size
        && paging::is_canonical(user_mailbox_address)
        && paging::is_canonical(virtual_end.saturating_sub(1))
        && virtual_end <= mailbox_end
}

pub(super) fn decode_exit_payload(
    scratch: &rite_scratch,
) -> Result<rite_exit_payload, &'static str> {
    if mem::size_of::<rite_exit_payload>() != 8 {
        return Err("rite_exit_layout_invalid");
    }
    Ok(rite_exit_payload {
        code: i32::from_le_bytes([scratch[0], scratch[1], scratch[2], scratch[3]]),
        reserved: u32::from_le_bytes([scratch[4], scratch[5], scratch[6], scratch[7]]),
    })
}

pub(super) fn scratch_is_zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|byte| *byte == 0)
}

pub(super) fn clear_and_verify_bytes(bytes: &mut [u8]) -> bool {
    for byte in bytes.iter_mut() {
        // SAFETY: The caller exclusively owns the complete mutable slice.
        unsafe { ptr::write_volatile(byte, 0) };
    }
    compiler_fence(Ordering::SeqCst);
    bytes.iter().all(|byte| {
        // SAFETY: The same exclusive slice remains live through verification.
        unsafe { ptr::read_volatile(byte) == 0 }
    })
}

unsafe fn read_mailbox_bytes(
    mailbox_alias: u64,
    offset: usize,
    destination: &mut [u8],
) -> Result<(), &'static str> {
    if !mailbox_span_fits(mailbox_alias, offset, destination.len()) {
        return Err("rite_mailbox_read_out_of_bounds");
    }
    let base = usize::try_from(mailbox_alias).map_err(|_| "rite_mailbox_alias_invalid")?;
    for (index, byte) in destination.iter_mut().enumerate() {
        // SAFETY: The kernel caller must retain exclusive ownership of this
        // checked one-page physical alias and keep it identity-mapped and
        // readable for the complete volatile copy.
        *byte = unsafe { ptr::read_volatile((base as *const u8).add(offset + index)) };
    }
    compiler_fence(Ordering::SeqCst);
    Ok(())
}

unsafe fn write_mailbox_bytes(
    mailbox_alias: u64,
    offset: usize,
    source: &[u8],
) -> Result<(), &'static str> {
    if !mailbox_span_fits(mailbox_alias, offset, source.len()) {
        return Err("rite_mailbox_write_out_of_bounds");
    }
    let base = usize::try_from(mailbox_alias).map_err(|_| "rite_mailbox_alias_invalid")?;
    for (index, byte) in source.iter().copied().enumerate() {
        // SAFETY: The kernel caller must retain exclusive ownership of this
        // checked one-page physical alias and keep it identity-mapped and
        // writable for the complete volatile copy.
        unsafe { ptr::write_volatile((base as *mut u8).add(offset + index), byte) };
    }
    compiler_fence(Ordering::SeqCst);
    Ok(())
}

fn mailbox_span_fits(mailbox_alias: u64, offset: usize, length: usize) -> bool {
    let Some(end) = offset.checked_add(length) else {
        return false;
    };
    mailbox_alias & (page_size as u64 - 1) == 0
        && end <= page_size
        && usize::try_from(mailbox_alias).is_ok()
        && mailbox_alias
            .checked_add(page_size as u64)
            .is_some_and(|limit| limit <= memory::address_limit)
}

#[cfg(test)]
mod tests {
    use anomalous_abi::{rite_payload_kind, rite_rights, rite_status};

    use super::*;

    const user_mailbox: u64 = 0x0000_7000_0000_3000;

    #[test]
    fn call_prefix_decodes_explicit_little_endian_wire_bytes() {
        let mut bytes = [0_u8; call_size];
        bytes[0..2].copy_from_slice(&(call_size as u16).to_le_bytes());
        bytes[2..4].copy_from_slice(&rite_operation::console_write.raw().to_le_bytes());
        bytes[4..6].copy_from_slice(&rite_payload_kind::utf8_text.raw().to_le_bytes());
        bytes[8..16].copy_from_slice(&rite_rights::console_write.to_le_bytes());
        bytes[16..20].copy_from_slice(&17_u32.to_le_bytes());
        bytes[20..24].copy_from_slice(&31_u32.to_le_bytes());
        let trace = [
            0x01, 0x12, 0x23, 0x34, 0x45, 0x56, 0x67, 0x78, 0x89, 0x9a, 0xab, 0xbc, 0xcd, 0xde,
            0xef, 0xf0,
        ];
        bytes[24..40].copy_from_slice(&trace);

        let call = decode_call_bytes(&bytes);

        assert_eq!(call.header_size as usize, call_size);
        assert_eq!(call.operation, rite_operation::console_write);
        assert_eq!(call.payload_kind, rite_payload_kind::utf8_text);
        assert_eq!(call.reserved, 0);
        assert_eq!(call.rights_present, rite_rights::console_write);
        assert_eq!(call.payload_size, 17);
        assert_eq!(call.payload_limit, 31);
        assert_eq!(call.trace_id, id_128::from_bytes(trace));
    }

    #[test]
    fn reply_prefix_encodes_explicit_little_endian_wire_bytes() {
        let trace = id_128::from_bytes([0xa5; 16]);
        let reply = rite_reply::new(
            rite_status::would_block,
            rite_payload_kind::none,
            0,
            0x1020_3040_5060_7080,
            trace,
        );

        let bytes = encode_reply_bytes(reply);

        assert_eq!(&bytes[0..2], &(reply_size as u16).to_le_bytes());
        assert_eq!(&bytes[2..4], &rite_status::would_block.raw().to_le_bytes());
        assert_eq!(&bytes[4..6], &rite_payload_kind::none.raw().to_le_bytes());
        assert_eq!(&bytes[6..8], &[0; 2]);
        assert_eq!(&bytes[8..16], &[0; 8]);
        assert_eq!(&bytes[16..24], &0x1020_3040_5060_7080_u64.to_le_bytes());
        assert_eq!(&bytes[24..40], &[0xa5; 16]);
    }

    #[test]
    fn payload_span_accepts_only_the_fixed_canonical_page() {
        assert!(payload_span_fits(user_mailbox, 0));
        assert!(payload_span_fits(user_mailbox, transport_payload_limit));
        assert!(!payload_span_fits(
            user_mailbox,
            transport_payload_limit + 1
        ));
        assert!(!payload_span_fits(0x0000_8000_0000_0000, 0));
        assert!(!payload_span_fits(u64::MAX - 32, 0));
    }

    #[test]
    fn mailbox_span_rejects_unaligned_overflowing_and_out_of_range_aliases() {
        assert!(mailbox_span_fits(0x2000, 0, page_size));
        assert!(mailbox_span_fits(0x2000, page_size, 0));
        assert!(!mailbox_span_fits(0x2001, 0, 1));
        assert!(!mailbox_span_fits(0x2000, page_size, 1));
        assert!(!mailbox_span_fits(u64::MAX & !(page_size as u64 - 1), 0, 1));
        assert!(!mailbox_span_fits(memory::address_limit, 0, 1));
    }

    #[test]
    fn exit_payload_decode_and_scratch_clear_are_exact() {
        let mut scratch = [0_u8; page_size];
        scratch[0..4].copy_from_slice(&(-42_i32).to_le_bytes());
        scratch[4..8].copy_from_slice(&0_u32.to_le_bytes());

        assert_eq!(
            decode_exit_payload(&scratch),
            Ok(rite_exit_payload::new(-42))
        );
        assert!(!scratch_is_zero(&scratch));
        assert!(clear_and_verify_bytes(&mut scratch));
        assert!(scratch_is_zero(&scratch));
    }
}
