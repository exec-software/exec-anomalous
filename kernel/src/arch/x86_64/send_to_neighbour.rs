//! Send something to a host, by its protocol address.
//!
//! Everything below this names a **hardware** address. A caller that wants to
//! send to 10.0.2.2 has had to know the six bytes to put at the front of the
//! frame, which is the one thing a protocol address exists so that nobody has
//! to know.
//!
//! So: give this a protocol address and a body, and it finds the hardware
//! address itself, or refuses because it does not know one yet.
//!
//! # Refusing, and not queueing
//!
//! A stack normally holds a packet while it resolves the address, and sends it
//! when the answer arrives. That needs somewhere to hold it, and this kernel
//! has no allocator: the hold would be a fixed buffer, and a fixed buffer
//! raises every question a queue raises -- how many, what to drop, what to
//! tell a caller whose packet was dropped later and elsewhere.
//!
//! This refuses instead, and **records the question on the way out**, so that
//! a caller which tries again after the answer has arrived succeeds. The
//! caller keeps its own body, which it already has, rather than this keeping a
//! copy of it.
//!
//! # Why nothing is nested
//!
//! Two things are borrowed here -- the neighbour table and the device -- and
//! neither is held while the other is taken. The address is looked up and the
//! table released *before* the device is borrowed.
//!
//! That is deliberate. Nested borrows of two independent slots have an order,
//! and an order is a thing to get wrong exactly once. There is no order here
//! to get wrong.

use super::network_device::send_error;
use super::virtio_network_frame::{ethernet, ethernet_header_bytes, frame_error};

/// The largest frame this will send, header included.
pub(super) const most_frame_bytes: usize = 1522;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum unsent {
    /// No hardware address is known for that host. The question has been
    /// recorded; ask again once it has been answered.
    address_unknown,
    /// The body does not fit a frame.
    too_large,
    /// There is no device, or somebody else holds it.
    no_device,
    /// The neighbour table is held by a caller further up this same stack.
    table_busy,
    /// The frame was built and the device would not take it.
    device_refused,
}

pub(super) const fn unsent_named(error: unsent) -> &'static str {
    match error {
        unsent::address_unknown => "address_unknown",
        unsent::too_large => "too_large",
        unsent::no_device => "no_device",
        unsent::table_busy => "table_busy",
        unsent::device_refused => "device_refused",
    }
}

/// Lay out a frame to a host whose hardware address is known.
///
/// Separated from the sending so that the laying out can be tested without a
/// device: everything that can be got wrong about a frame is in here, and
/// none of it needs QEMU to find out.
pub(super) fn frame_to(
    into: &mut [u8],
    to: [u8; 6],
    from: [u8; 6],
    carrying: u16,
    body: &[u8],
) -> Result<usize, frame_error> {
    let header = ethernet(into, to, from, carrying.to_be_bytes(), body.len())?;
    // `ethernet` has already refused a buffer too small for both, so this
    // cannot be out of range; written as a checked copy regardless, because
    // the alternative is a panic reachable from a length a caller chose.
    let Some(room) = into.get_mut(header..header + body.len()) else {
        return Err(frame_error::too_short);
    };
    room.copy_from_slice(body);
    Ok(header + body.len())
}

/// Send `body` to the host at `protocol`, as `carrying`.
///
/// Returns how many bytes went out, which is the body plus a header and not
/// the size of any buffer.
///
/// Not built for the host: there is no published device there to borrow, which
/// is the whole reason [`frame_to`] is a separate function.
#[cfg(not(test))]
pub(super) fn send_to(protocol: [u8; 4], carrying: u16, body: &[u8]) -> Result<usize, unsent> {
    use super::published_neighbours::with_neighbours;
    use super::published_network_device::with_network_device;

    if ethernet_header_bytes + body.len() > most_frame_bytes {
        return Err(unsent::too_large);
    }

    // Look the address up, and record the question if there is none. Both
    // happen under one borrow so that a second caller cannot see a state where
    // the address is absent and nothing has been asked.
    let Ok(known) = with_neighbours(|known| {
        let found = known.look_up(protocol);
        if found.is_none() {
            known.ask(protocol, super::quiet_moment::tick_now());
        }
        found
    }) else {
        return Err(unsent::table_busy);
    };
    // The table is released here, before the device is taken.
    let Some(to) = known else {
        // The question has been asked; hold the payload so that there is
        // something to send when it is answered. Until this, the packet was
        // built and dropped, and every first word to a stranger was lost.
        //
        // A failure to hold does not change the refusal: the caller is told
        // the address is unknown either way, and the packet is gone either
        // way. What changes is whether anything can finish the job later.
        let _ = super::published_waiting_packets::with_waiting_packets(|packets| {
            packets.hold(protocol, carrying, body, super::quiet_moment::tick_now())
        });
        // And actually ask. Until now `known.ask` above recorded the question
        // in the table and nothing put one on the wire: a packet was held for
        // an answer to a question **that was never asked**, and waited out its
        // welcome for want of anyone having been told it was wanted.
        //
        // The question goes to every station on the segment, not through this
        // function, because this function resolves its destination through the
        // table the answer would fill.
        super::count_a_question(super::ask_who_holds::ask(protocol));
        return Err(unsent::address_unknown);
    };

    let mut frame = [0u8; most_frame_bytes];
    match with_network_device(|device| {
        let length = match frame_to(&mut frame, to, device.mac(), carrying, body) {
            Ok(length) => length,
            Err(_) => return Err(unsent::too_large),
        };
        match device.send(&frame[..length]) {
            Ok(()) => Ok(length),
            Err(send_error::still_sending) => Err(unsent::device_refused),
            Err(_) => Err(unsent::device_refused),
        }
    }) {
        Ok(sent) => sent,
        Err(_) => Err(unsent::no_device),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const us: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const gateway: [u8; 6] = [0x52, 0x55, 0x0a, 0x00, 0x02, 0x02];

    #[test]
    fn a_frame_is_laid_out_with_the_learned_address_in_front() {
        let mut frame = [0u8; most_frame_bytes];
        let body = [1u8, 2, 3, 4];
        let length = frame_to(&mut frame, gateway, us, 0x0806, &body).unwrap();
        assert_eq!(length, ethernet_header_bytes + body.len());
        assert_eq!(
            &frame[..6],
            &gateway,
            "the destination is the host asked for"
        );
        assert_eq!(&frame[6..12], &us, "and this interface is the sender");
        assert_eq!(&frame[12..14], &[0x08, 0x06]);
        assert_eq!(&frame[14..18], &body);
    }

    #[test]
    fn the_destination_is_not_broadcast() {
        // The failure this layer exists to prevent: a frame that reaches the
        // host because everybody got it, which looks exactly like a frame that
        // was addressed properly.
        let mut frame = [0u8; most_frame_bytes];
        frame_to(&mut frame, gateway, us, 0x0800, &[0; 20]).unwrap();
        assert_ne!(&frame[..6], &[0xff; 6]);
    }

    #[test]
    fn a_body_too_large_for_the_buffer_is_refused_rather_than_truncated() {
        let mut frame = [0u8; 32];
        let body = [0u8; 64];
        assert_eq!(
            frame_to(&mut frame, gateway, us, 0x0800, &body),
            Err(frame_error::too_short)
        );
    }

    #[test]
    fn a_body_that_exactly_fills_the_buffer_is_laid_out() {
        let mut frame = [0u8; ethernet_header_bytes + 4];
        let body = [9u8; 4];
        let length = frame_to(&mut frame, gateway, us, 0x0800, &body).unwrap();
        assert_eq!(length, frame.len());
        assert_eq!(&frame[ethernet_header_bytes..], &body);
    }

    #[test]
    fn an_empty_body_is_a_header_and_nothing_more() {
        let mut frame = [0u8; most_frame_bytes];
        let length = frame_to(&mut frame, gateway, us, 0x0806, &[]).unwrap();
        assert_eq!(length, ethernet_header_bytes);
    }

    #[test]
    fn the_length_returned_is_the_frame_and_not_the_buffer() {
        // A device told to read the whole buffer would transmit whatever
        // followed the body, which is why this is the one number a caller
        // must not get from `.len()`.
        let mut frame = [0u8; most_frame_bytes];
        let length = frame_to(&mut frame, gateway, us, 0x0800, &[7; 10]).unwrap();
        assert_eq!(length, ethernet_header_bytes + 10);
        assert!(length < frame.len());
    }

    #[test]
    fn every_refusal_is_named_distinctly() {
        let named = [
            unsent_named(unsent::address_unknown),
            unsent_named(unsent::too_large),
            unsent_named(unsent::no_device),
            unsent_named(unsent::table_busy),
            unsent_named(unsent::device_refused),
        ];
        for (index, one) in named.iter().enumerate() {
            assert!(!one.is_empty());
            for other in &named[index + 1..] {
                assert_ne!(one, other);
            }
        }
    }
}
