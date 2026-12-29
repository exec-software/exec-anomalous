//! What an arriving frame says it is.
//!
//! The first thing above the device, and the reason for it: until now a frame
//! was read where it arrived, by indexing its bytes. Two places did that --
//! the probe's report and the kernel's check that the segment had answered --
//! and the second had to be written knowing that Ethernet puts the
//! destination first and the type at twelve, which is not something a caller
//! should have to know to ask "is this for me?".
//!
//! Nothing here acts on a frame. It says who it is addressed to, who sent it,
//! what it carries, and where the body starts; deciding what to do about that
//! is the business of whatever asked.
//!
//! No state and no device: a frame is bytes, and reading it is a function of
//! those bytes alone. That is what makes this the first part of this work that
//! is wholly exercised on the host.

/// How many bytes an Ethernet header takes: two addresses and a type.
pub(super) const header_bytes: usize = 14;

/// Who a frame was addressed to, as this interface sees it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum addressed {
    /// To this interface, by the address the device published for it.
    to_us,
    /// To every interface on the segment.
    broadcast,
    /// To a group. Told apart from broadcast because broadcast *is* a group
    /// address and collapsing them would make "everyone" and "some set"
    /// indistinguishable to a caller deciding whether to answer.
    group,
    /// To somebody else. A frame this kernel should not have been given, which
    /// is worth saying rather than dropping silently.
    elsewhere,
}

/// What a frame carries. Named, so that a caller asks for a protocol rather
/// than remembering a number.
pub(super) const address_resolution: u16 = 0x0806;
pub(super) const internet: u16 = 0x0800;

/// An arriving frame, read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct arrival {
    pub(super) to: addressed,
    /// Who sent it, by the Ethernet header. A protocol body may name a
    /// different sender, and for ARP that difference is meaningful, so the
    /// two are never conflated here.
    pub(super) from: [u8; 6],
    /// What it carries.
    pub(super) carrying: u16,
    /// Where the body starts and how long it is, as offsets into the frame
    /// handed in. Offsets and not a slice, so that a caller holding the frame
    /// keeps one borrow of it rather than two.
    pub(super) body_at: usize,
    pub(super) body_bytes: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum arrival_error {
    /// Shorter than a header, so there is nothing to read.
    too_short,
}

pub(super) const fn arrival_named(error: arrival_error) -> &'static str {
    match error {
        arrival_error::too_short => "too_short",
    }
}

/// Read an arriving frame, as seen by an interface with address `mac`.
pub(super) fn read(frame: &[u8], mac: [u8; 6]) -> Result<arrival, arrival_error> {
    if frame.len() < header_bytes {
        return Err(arrival_error::too_short);
    }
    let to: [u8; 6] = match frame[..6].try_into() {
        Ok(to) => to,
        // Unreachable: six bytes from a slice of at least fourteen. Refused
        // rather than unwrapped, because a panic in a frame reader is a frame
        // deciding whether this kernel keeps running.
        Err(_) => return Err(arrival_error::too_short),
    };
    let from: [u8; 6] = match frame[6..12].try_into() {
        Ok(from) => from,
        Err(_) => return Err(arrival_error::too_short),
    };
    Ok(arrival {
        to: addressed_to(to, mac),
        from,
        carrying: u16::from_be_bytes([frame[12], frame[13]]),
        body_at: header_bytes,
        body_bytes: frame.len() - header_bytes,
    })
}

/// Who the frame is for.
///
/// Checked in this order, and only two thirds of that order matter.
///
/// **Our own address before the group bit** is behaviour, and is tested: an
/// address with the group bit set is a legal unicast address for a device to
/// be given, and a frame to our own address is for us whatever that bit says.
/// Checking the bit first reports such a frame as a group and the test fails.
///
/// **Broadcast before the group bit** is behaviour too: broadcast is the group
/// of everybody, and checking the bit first would report every broadcast as
/// merely one group among many.
///
/// **Our own address before broadcast** is *not* behaviour, and saying so is
/// the point: swapping those two changes nothing any test can see, because it
/// only matters to an interface whose own address is the broadcast address,
/// and no device has one. It is written this way to read in the order a
/// caller thinks -- mine, everyone's, some group's, somebody else's -- and not
/// because anything depends on it.
fn addressed_to(to: [u8; 6], mac: [u8; 6]) -> addressed {
    if to == mac {
        addressed::to_us
    } else if to == [0xff; 6] {
        addressed::broadcast
    } else if to[0] & 1 != 0 {
        addressed::group
    } else {
        addressed::elsewhere
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const us: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const them: [u8; 6] = [0x52, 0x55, 0x0a, 0x00, 0x02, 0x02];

    fn frame(to: [u8; 6], from: [u8; 6], carrying: u16, body: &[u8]) -> [u8; 64] {
        let mut out = [0u8; 64];
        out[..6].copy_from_slice(&to);
        out[6..12].copy_from_slice(&from);
        out[12..14].copy_from_slice(&carrying.to_be_bytes());
        out[14..14 + body.len()].copy_from_slice(body);
        out
    }

    #[test]
    fn a_frame_to_this_interface_is_read_whole() {
        let bytes = frame(us, them, address_resolution, &[1, 2, 3]);
        let read = read(&bytes, us).unwrap();
        assert_eq!(read.to, addressed::to_us);
        assert_eq!(read.from, them);
        assert_eq!(read.carrying, address_resolution);
        assert_eq!(read.body_at, 14);
        assert_eq!(read.body_bytes, 50);
    }

    #[test]
    fn the_four_ways_a_frame_can_be_addressed_are_told_apart() {
        let cases = [
            (us, addressed::to_us),
            ([0xff; 6], addressed::broadcast),
            ([0x01, 0x00, 0x5e, 0, 0, 1], addressed::group),
            (them, addressed::elsewhere),
        ];
        for (to, expected) in cases {
            let bytes = frame(to, them, internet, &[]);
            assert_eq!(
                read(&bytes, us).unwrap().to,
                expected,
                "addressed to {to:?}"
            );
        }
    }

    #[test]
    fn broadcast_is_not_reported_as_a_group() {
        // Broadcast has the group bit set, so a check that asked only about
        // that bit would call every broadcast a group and a caller deciding
        // whether to answer "everybody" could not tell.
        assert_eq!(addressed_to([0xff; 6], us), addressed::broadcast);
        assert_ne!(addressed_to([0xff; 6], us), addressed::group);
    }

    #[test]
    fn a_frame_addressed_to_this_interface_wins_over_the_group_bit() {
        // A device given an address with the group bit set is unusual and not
        // this reader's to refuse: a frame to our own address is for us.
        let odd: [u8; 6] = [0x01, 0x54, 0x00, 0x12, 0x34, 0x56];
        assert_eq!(addressed_to(odd, odd), addressed::to_us);
    }

    #[test]
    fn the_type_is_read_in_the_order_the_wire_uses() {
        // Big-endian, which is the one thing about Ethernet that a caller
        // reading bytes by hand gets wrong and never notices until the number
        // is compared with a constant.
        let bytes = frame(us, them, 0x0806, &[]);
        assert_eq!(bytes[12], 0x08);
        assert_eq!(bytes[13], 0x06);
        assert_eq!(read(&bytes, us).unwrap().carrying, 0x0806);
    }

    #[test]
    fn the_sender_comes_from_the_header_and_not_from_the_body() {
        // The body here names a different sender, which is legitimate for ARP
        // and is why the two are kept apart.
        let mut body = [0u8; 20];
        body[8..14].copy_from_slice(&[9, 9, 9, 9, 9, 9]);
        let bytes = frame(us, them, address_resolution, &body);
        assert_eq!(read(&bytes, us).unwrap().from, them);
    }

    #[test]
    fn anything_shorter_than_a_header_is_refused() {
        let bytes = frame(us, them, internet, &[]);
        for length in 0..header_bytes {
            assert_eq!(
                read(&bytes[..length], us),
                Err(arrival_error::too_short),
                "{length} bytes"
            );
        }
        // And exactly a header is read, with an empty body: a frame can carry
        // nothing and still say who it is from.
        let read = read(&bytes[..header_bytes], us).unwrap();
        assert_eq!(read.body_bytes, 0);
        assert_eq!(read.body_at, header_bytes);
    }

    #[test]
    fn every_refusal_is_named_and_distinct() {
        assert_eq!(arrival_named(arrival_error::too_short), "too_short");
    }
}
