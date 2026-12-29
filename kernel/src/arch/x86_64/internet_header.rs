//! The IPv4 header, written and read.
//!
//! Every packet this kernel sends or reads above the segment begins with these
//! twenty bytes. They say how long the packet is, what it carries, and between
//! which two addresses — and the last of those is needed by UDP, whose own
//! checksum covers addresses it does not carry.
//!
//! Only the fixed header is handled. A header with options is legal and
//! longer, and reading what follows at a fixed offset would read the options
//! as a payload, so such a packet is refused rather than misread.
//!
//! `internet_echo` carries its own copy of this, written before this module
//! existed. Collapsing the two is follow-up work and is left out here so that
//! the echo path's tests stay untouched by this change.

use super::internet_checksum::{checksum, verified};

pub(super) const header_bytes: usize = 20;

const version_and_length: usize = 0;
const total_length: usize = 2;
const identification: usize = 4;
const flags_and_offset: usize = 6;
const time_to_live: usize = 8;
const protocol_field: usize = 9;
const header_checksum: usize = 10;
const source_address: usize = 12;
const destination_address: usize = 16;

/// What a header says, once it has been checked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct header {
    pub(super) from: [u8; 4],
    pub(super) to: [u8; 4],
    pub(super) protocol: u8,
    /// Where the payload begins and how long the header says it is.
    pub(super) payload_at: usize,
    pub(super) payload_bytes: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum header_error {
    too_short,
    /// Not IPv4, or carrying options this does not read.
    not_plain_internet,
    sum_wrong,
    /// The length the header claims does not fit what arrived.
    length_disagrees,
}

/// Write a header for a packet of `payload_bytes` from `from` to `to`.
pub(super) fn write(
    into: &mut [u8],
    from: [u8; 4],
    to: [u8; 4],
    protocol: u8,
    payload_bytes: usize,
    identity: u16,
) -> Result<usize, header_error> {
    let whole = header_bytes + payload_bytes;
    if into.len() < whole || u16::try_from(whole).is_err() {
        return Err(header_error::too_short);
    }
    let head = &mut into[..header_bytes];
    for byte in head.iter_mut() {
        *byte = 0;
    }
    head[version_and_length] = 0x45;
    head[total_length..total_length + 2].copy_from_slice(&(whole as u16).to_be_bytes());
    head[identification..identification + 2].copy_from_slice(&identity.to_be_bytes());
    // Nothing here fragments, and nothing here could reassemble a fragment, so
    // say so rather than inviting one.
    head[flags_and_offset] = 0x40;
    head[time_to_live] = 64;
    head[protocol_field] = protocol;
    head[source_address..source_address + 4].copy_from_slice(&from);
    head[destination_address..destination_address + 4].copy_from_slice(&to);
    // Taken with the field zero, which it is because the header was cleared.
    let sum = checksum(&head[..header_bytes]);
    head[header_checksum..header_checksum + 2].copy_from_slice(&sum.to_be_bytes());
    Ok(header_bytes)
}

/// Read a header, checking its own sum before anything depends on its fields.
pub(super) fn read(packet: &[u8]) -> Result<header, header_error> {
    if packet.len() < header_bytes {
        return Err(header_error::too_short);
    }
    if packet[version_and_length] != 0x45 {
        return Err(header_error::not_plain_internet);
    }
    if !verified(&packet[..header_bytes]) {
        return Err(header_error::sum_wrong);
    }
    let claimed = u16::from_be_bytes([packet[total_length], packet[total_length + 1]]) as usize;
    if claimed < header_bytes || claimed > packet.len() {
        return Err(header_error::length_disagrees);
    }
    let mut from = [0u8; 4];
    let mut to = [0u8; 4];
    from.copy_from_slice(&packet[source_address..source_address + 4]);
    to.copy_from_slice(&packet[destination_address..destination_address + 4]);
    Ok(header {
        from,
        to,
        protocol: packet[protocol_field],
        payload_at: header_bytes,
        payload_bytes: claimed - header_bytes,
    })
}

pub(super) const fn header_named(error: header_error) -> &'static str {
    match error {
        header_error::too_short => "too_short",
        header_error::not_plain_internet => "not_plain_internet",
        header_error::sum_wrong => "sum_wrong",
        header_error::length_disagrees => "length_disagrees",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const here: [u8; 4] = [10, 0, 2, 15];
    const there: [u8; 4] = [255, 255, 255, 255];

    #[test]
    fn a_header_reads_back_as_what_was_written() {
        let mut bytes = [0xaau8; 40];
        assert_eq!(write(&mut bytes, here, there, 17, 13, 0x1234), Ok(20));
        assert_eq!(
            read(&bytes[..33]),
            Ok(header {
                from: here,
                to: there,
                protocol: 17,
                payload_at: 20,
                payload_bytes: 13,
            })
        );
        // The payload past the header is untouched by the write, which is what
        // lets a caller fill it either before or after.
        assert!(bytes[20..].iter().all(|byte| *byte == 0xaa));
    }

    #[test]
    fn a_header_that_cannot_be_trusted_is_refused() {
        let mut bytes = [0u8; 40];
        write(&mut bytes, here, there, 17, 13, 1).unwrap();
        let good = bytes;

        let mut damaged = good;
        damaged[header_checksum] ^= 0xff;
        assert_eq!(read(&damaged[..33]), Err(header_error::sum_wrong));

        // IPv6, and IPv4 with options, which is longer than this reads.
        for byte in [0x60, 0x46] {
            let mut other = good;
            other[version_and_length] = byte;
            assert_eq!(read(&other[..33]), Err(header_error::not_plain_internet));
        }

        // A header claiming more than arrived. The sum is redone, or the
        // earlier check catches it and this passes for the wrong reason.
        let mut lying = good;
        lying[total_length..total_length + 2].copy_from_slice(&999u16.to_be_bytes());
        lying[header_checksum..header_checksum + 2].copy_from_slice(&[0, 0]);
        let sum = checksum(&lying[..header_bytes]);
        lying[header_checksum..header_checksum + 2].copy_from_slice(&sum.to_be_bytes());
        assert_eq!(read(&lying[..33]), Err(header_error::length_disagrees));

        assert_eq!(read(&good[..19]), Err(header_error::too_short));
        let mut small = [0u8; 8];
        assert_eq!(
            write(&mut small, here, there, 17, 13, 1),
            Err(header_error::too_short)
        );
    }

    #[test]
    fn every_refusal_is_named_distinctly() {
        let named = [
            header_error::too_short,
            header_error::not_plain_internet,
            header_error::sum_wrong,
            header_error::length_disagrees,
        ];
        for (index, error) in named.iter().enumerate() {
            assert!(!header_named(*error).is_empty());
            for other in &named[index + 1..] {
                assert_ne!(header_named(*error), header_named(*other));
            }
        }
    }
}
