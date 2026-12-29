//! A datagram with ports on it.
//!
//! UDP adds two things to IPv4: a pair of ports, which is how one host's
//! several conversations are told apart, and a checksum that covers more than
//! the datagram.
//!
//! That checksum is the reason this is its own module. It is taken over a
//! *pseudo-header* — the source and destination addresses, the protocol
//! number, and the datagram's length — which is never transmitted and exists
//! only to be summed. A receiver rebuilds it from the IPv4 header it already
//! has. The effect is that a datagram delivered to the wrong address or the
//! wrong protocol fails its own checksum, so UDP borrows an integrity check on
//! fields it does not carry.
//!
//! The length appears twice, once in the pseudo-header and once in the
//! datagram's own header, and both are summed. Getting one of them wrong
//! produces a datagram that is discarded in silence.

use super::internet_checksum::{finish, partial};

/// Source port, destination port, length, checksum.
pub(super) const datagram_header_bytes: usize = 8;
/// The pseudo-header: two addresses, a zero, a protocol, and a length.
const pseudo_header_bytes: usize = 12;
/// The protocol number IPv4 gives UDP, which the pseudo-header carries.
const udp: u8 = 17;

const source_port: usize = 0;
const destination_port: usize = 2;
const datagram_length: usize = 4;
const datagram_checksum: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum udp_error {
    /// The buffer handed over is not long enough for header and payload.
    too_short,
    /// The datagram is shorter than its own header.
    truncated,
    /// The length the header claims does not match what arrived.
    length_disagrees,
    /// The checksum does not check against the pseudo-header rebuilt here.
    sum_wrong,
    /// Addressed to a port nothing here is listening on.
    wrong_port,
}

/// What arrived, and where in the buffer its payload sits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct received {
    pub(super) from_port: u16,
    pub(super) to_port: u16,
    /// Where the payload begins and ends within the datagram.
    pub(super) payload_at: usize,
    pub(super) payload_bytes: usize,
}

/// Sum a pseudo-header for `from` to `to` carrying `length` bytes of UDP.
///
/// Twelve bytes, even, so it is always safe as a non-final piece.
fn pseudo(from: [u8; 4], to: [u8; 4], length: u16) -> u32 {
    let mut block = [0u8; pseudo_header_bytes];
    block[..4].copy_from_slice(&from);
    block[4..8].copy_from_slice(&to);
    // Byte 8 is a zero the specification puts there, byte 9 the protocol.
    block[9] = udp;
    block[10..12].copy_from_slice(&length.to_be_bytes());
    partial(&block)
}

/// Write a datagram into `into`, with `payload` after the header.
///
/// Returns the datagram's whole length, which is what the IPv4 header above it
/// must be told to carry.
pub(super) fn write(
    into: &mut [u8],
    from: [u8; 4],
    to: [u8; 4],
    from_port: u16,
    to_port: u16,
    payload: &[u8],
) -> Result<usize, udp_error> {
    let whole = datagram_header_bytes + payload.len();
    if into.len() < whole {
        return Err(udp_error::too_short);
    }
    let Ok(length) = u16::try_from(whole) else {
        return Err(udp_error::too_short);
    };
    let datagram = &mut into[..whole];
    datagram[source_port..source_port + 2].copy_from_slice(&from_port.to_be_bytes());
    datagram[destination_port..destination_port + 2].copy_from_slice(&to_port.to_be_bytes());
    datagram[datagram_length..datagram_length + 2].copy_from_slice(&length.to_be_bytes());
    // Zero while the sum is taken, because the sum covers the field.
    datagram[datagram_checksum..datagram_checksum + 2].copy_from_slice(&[0, 0]);
    datagram[datagram_header_bytes..].copy_from_slice(payload);

    // The pseudo-header first, which is even, then the datagram, whose payload
    // may be odd and is therefore last.
    let sum = finish(pseudo(from, to, length) + partial(datagram));
    // A computed sum of zero is transmitted as all ones. Zero is reserved to
    // mean "no checksum was computed", so a datagram that honestly sums to
    // zero must say so the other way or a receiver will not check it. The two
    // are equal in one's-complement arithmetic, which is what makes this
    // substitution sound rather than a fudge.
    let written = if sum == 0 { 0xffff } else { sum };
    datagram[datagram_checksum..datagram_checksum + 2].copy_from_slice(&written.to_be_bytes());
    Ok(whole)
}

/// Read a datagram addressed to `expect_port`, checking it against the
/// addresses the IPv4 header carried.
pub(super) fn read(
    datagram: &[u8],
    from: [u8; 4],
    to: [u8; 4],
    expect_port: u16,
) -> Result<received, udp_error> {
    if datagram.len() < datagram_header_bytes {
        return Err(udp_error::truncated);
    }
    let claimed =
        u16::from_be_bytes([datagram[datagram_length], datagram[datagram_length + 1]]) as usize;
    // The header's own length must agree with what arrived. Trusting the
    // buffer instead would sum padding a device left after the datagram.
    if claimed < datagram_header_bytes || claimed > datagram.len() {
        return Err(udp_error::length_disagrees);
    }
    let whole = &datagram[..claimed];

    let to_port = u16::from_be_bytes([whole[destination_port], whole[destination_port + 1]]);
    if to_port != expect_port {
        return Err(udp_error::wrong_port);
    }

    // A zero checksum means the sender computed none, which IPv4 permits. It
    // is accepted rather than refused: refusing would discard datagrams the
    // specification says are valid, and nothing here depends on UDP's
    // integrity check that IPv4's own does not already cover.
    let carried = u16::from_be_bytes([whole[datagram_checksum], whole[datagram_checksum + 1]]);
    if carried != 0 {
        let sum = finish(pseudo(from, to, claimed as u16) + partial(whole));
        // A block carrying its own correct sum sums to zero once complemented,
        // which is the same test the other sums use, read the other way round.
        if sum != 0 {
            return Err(udp_error::sum_wrong);
        }
    }

    Ok(received {
        from_port: u16::from_be_bytes([whole[source_port], whole[source_port + 1]]),
        to_port,
        payload_at: datagram_header_bytes,
        payload_bytes: claimed - datagram_header_bytes,
    })
}

/// How a refusal is named in the record the kernel writes.
pub(super) const fn udp_named(error: udp_error) -> &'static str {
    match error {
        udp_error::too_short => "too_short",
        udp_error::truncated => "truncated",
        udp_error::length_disagrees => "length_disagrees",
        udp_error::sum_wrong => "sum_wrong",
        udp_error::wrong_port => "wrong_port",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const here: [u8; 4] = [10, 0, 2, 15];
    const there: [u8; 4] = [10, 0, 2, 2];
    const payload: [u8; 5] = [0x68, 0x65, 0x6c, 0x6c, 0x6f];

    fn a_datagram() -> ([u8; 64], usize) {
        let mut bytes = [0xaau8; 64];
        let length = write(&mut bytes, here, there, 68, 67, &payload).unwrap();
        (bytes, length)
    }

    #[test]
    fn a_swapped_pair_of_addresses_is_invisible_to_the_sum() {
        // A limitation of this checksum, not a fault in this code, and worth
        // knowing before relying on it: the pseudo-header is a *sum*, and
        // addition does not care about order. Exchanging the source and
        // destination addresses therefore produces the same sum, so a
        // datagram read with the pair the wrong way round passes its own
        // check.
        //
        // This was measured. A live transfer read with the addresses swapped
        // completed normally; read with a *different* address, every block
        // was refused. So the sum does cover the addresses -- it simply
        // cannot tell which is which, and anything that needs to know must
        // look at the header rather than trust the sum to have checked.
        let from = [10, 0, 2, 2];
        let to = [10, 0, 2, 15];
        assert_eq!(pseudo(from, to, 100), pseudo(to, from, 100));
        // A genuinely different address is a different sum, which is what
        // makes the check worth having at all.
        assert_ne!(pseudo(from, to, 100), pseudo([10, 0, 2, 7], to, 100));
        // And the length is covered, which is the other field the datagram
        // does not carry twice.
        assert_ne!(pseudo(from, to, 100), pseudo(from, to, 101));
    }

    #[test]
    fn a_datagram_carries_its_ports_its_length_and_a_sum_that_checks() {
        let (bytes, length) = a_datagram();
        assert_eq!(length, datagram_header_bytes + payload.len());
        assert_eq!(&bytes[source_port..source_port + 2], &[0, 68]);
        assert_eq!(&bytes[destination_port..destination_port + 2], &[0, 67]);
        assert_eq!(&bytes[datagram_length..datagram_length + 2], &[0, 13]);
        assert_eq!(&bytes[datagram_header_bytes..length], &payload);
        // Read back through the same addresses, which is the only way the sum
        // can be checked at all.
        assert_eq!(
            read(&bytes[..length], here, there, 67),
            Ok(received {
                from_port: 68,
                to_port: 67,
                payload_at: 8,
                payload_bytes: 5,
            })
        );
    }

    #[test]
    fn the_sum_covers_addresses_the_datagram_does_not_carry() {
        // This is the whole point of the pseudo-header: a datagram delivered
        // under the wrong addresses fails its own checksum, even though none
        // of its own bytes changed. Nothing else in the stack catches that.
        let (bytes, length) = a_datagram();
        assert!(read(&bytes[..length], here, there, 67).is_ok());
        assert_eq!(
            read(&bytes[..length], here, [10, 0, 2, 3], 67),
            Err(udp_error::sum_wrong)
        );
        assert_eq!(
            read(&bytes[..length], [10, 0, 2, 16], there, 67),
            Err(udp_error::sum_wrong)
        );
    }

    #[test]
    fn the_length_is_summed_twice_so_changing_it_breaks_the_sum() {
        // The length sits in the pseudo-header and in the datagram's own
        // header. A receiver rebuilds the first from the second, so the two
        // can only disagree by the datagram having been damaged.
        let (mut bytes, length) = a_datagram();
        bytes[datagram_length + 1] = 12;
        assert_eq!(
            read(&bytes[..length], here, there, 67),
            Err(udp_error::sum_wrong)
        );
    }

    #[test]
    fn a_sum_of_zero_is_written_as_all_ones() {
        // Zero is reserved to mean "no checksum", so a datagram that honestly
        // sums to zero has to say so the other way. The two are equal in
        // one's-complement arithmetic. Finding a payload that sums to zero is
        // a search, so this does it rather than asserting the rule abstractly.
        let mut found = false;
        for high in 0..=u8::MAX {
            for low in 0..=u8::MAX {
                let mut bytes = [0u8; 16];
                let length = write(&mut bytes, here, there, 68, 67, &[high, low]).unwrap();
                let carried =
                    u16::from_be_bytes([bytes[datagram_checksum], bytes[datagram_checksum + 1]]);
                // Whatever the payload, the field is never left zero.
                assert_ne!(carried, 0, "a datagram went out with no checksum");
                if carried == 0xffff {
                    // And all ones still verifies, read back.
                    assert!(read(&bytes[..length], here, there, 67).is_ok());
                    found = true;
                }
            }
        }
        assert!(found, "no payload produced the reserved sum");
    }

    #[test]
    fn a_datagram_without_a_checksum_is_accepted() {
        // Zero means the sender computed none, which IPv4 permits. Refusing it
        // would discard valid datagrams.
        let (mut bytes, length) = a_datagram();
        bytes[datagram_checksum] = 0;
        bytes[datagram_checksum + 1] = 0;
        assert!(read(&bytes[..length], here, there, 67).is_ok());
        // But a wrong sum is not the same as no sum.
        bytes[datagram_checksum] = 0x12;
        assert_eq!(
            read(&bytes[..length], here, there, 67),
            Err(udp_error::sum_wrong)
        );
    }

    #[test]
    fn every_refusal_is_reachable_and_named() {
        let (bytes, length) = a_datagram();
        assert_eq!(
            read(&bytes[..7], here, there, 67),
            Err(udp_error::truncated)
        );
        // A header claiming more than arrived, and less than a header.
        let mut lying = bytes;
        lying[datagram_length..datagram_length + 2].copy_from_slice(&999u16.to_be_bytes());
        assert_eq!(
            read(&lying[..length], here, there, 67),
            Err(udp_error::length_disagrees)
        );
        lying[datagram_length..datagram_length + 2].copy_from_slice(&4u16.to_be_bytes());
        assert_eq!(
            read(&lying[..length], here, there, 67),
            Err(udp_error::length_disagrees)
        );
        // The wrong port is checked before the sum, because a datagram for
        // somebody else is not damaged, merely not ours.
        assert_eq!(
            read(&bytes[..length], here, there, 53),
            Err(udp_error::wrong_port)
        );
        let mut small = [0u8; 4];
        assert_eq!(
            write(&mut small, here, there, 68, 67, &payload),
            Err(udp_error::too_short)
        );

        let named = [
            udp_error::too_short,
            udp_error::truncated,
            udp_error::length_disagrees,
            udp_error::sum_wrong,
            udp_error::wrong_port,
        ];
        for (index, error) in named.iter().enumerate() {
            assert!(!udp_named(*error).is_empty());
            for other in &named[index + 1..] {
                assert_ne!(udp_named(*error), udp_named(*other));
            }
        }
    }

    #[test]
    fn an_odd_payload_sums_the_same_read_as_written() {
        // The payload is the only piece that may be odd, and it is last, which
        // is the condition `partial` states. An odd payload that read back
        // correctly is that condition holding in the one place it matters.
        for length in 0..9 {
            let body: [u8; 9] = core::array::from_fn(|n| 0x30 + n as u8);
            let mut bytes = [0xaau8; 32];
            let whole = write(&mut bytes, here, there, 68, 67, &body[..length]).unwrap();
            let read_back = read(&bytes[..whole], here, there, 67).unwrap();
            assert_eq!(read_back.payload_bytes, length);
            assert_eq!(
                &bytes[read_back.payload_at..read_back.payload_at + length],
                &body[..length]
            );
        }
    }
}
