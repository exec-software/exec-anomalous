//! Asking the segment who holds an address.
//!
//! # What was here before
//!
//! `neighbours::ask` **records** a question. It sets a field. Nothing in this
//! kernel ever put a question on the wire outside one hand-built body in the
//! delivery probe, and that body was sent with
//! [`send_to_neighbour::send_to`], which resolves its destination through the
//! neighbours table.
//!
//! That is circular, and it is the reason it looked like it worked: the probe
//! asks about the gateway, whose hardware address DHCP has already learned, so
//! the question reaches a host the table already knows. **An address the table
//! does not know cannot be asked about that way at all** -- the send refuses
//! for want of the very answer the question would fetch.
//!
//! # Broadcast
//!
//! A question has no addressee. It goes to every station on the segment, at
//! the all-ones hardware address, and whoever holds the address answers. This
//! is the first frame this kernel has ever sent that is not addressed to one
//! host: there was no broadcast address anywhere in it before.
//!
//! So this does not go through `send_to`. It builds the frame with the
//! broadcast address in front and hands it to the device, because a question
//! cannot be made to wait on its own answer.

use super::address_resolution::{body_bytes, request};
use super::ethernet_arrival::address_resolution as carries_resolution;
// Only the sending half needs these, and the sending half is not in the test
// build: the one device is published behind an accessor that exists only
// outside tests. The layout half below is pure and is tested.
#[cfg(not(test))]
use super::network_device::send_error;
#[cfg(not(test))]
use super::send_to_neighbour::{frame_to, most_frame_bytes};

/// Every station on the segment.
pub(super) const everyone: [u8; 6] = [0xff; 6];

/// Hardware kind 1, ethernet; protocol 0x0800, internet. The pair a question
/// has to name so that the answer is about the same two things.
const ethernet: u16 = 1;
const internet: u16 = 0x0800;

/// Why a question could not be asked.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(in crate::arch) enum unasked {
    /// No device to ask through.
    no_device,
    /// The device would not take the frame.
    device_refused,
    /// This host has no address of its own to ask from. A question names the
    /// asker so the answer knows where to go; without one there is nothing to
    /// put in that field and nobody could reply.
    no_address_of_ours,
}

/// What a refusal is called.
pub(in crate::arch) const fn unasked_named(error: unasked) -> &'static str {
    match error {
        unasked::no_device => "no_device",
        unasked::device_refused => "device_refused",
        unasked::no_address_of_ours => "no_address_of_ours",
    }
}

/// Lay out the question. Separate from sending it so it can be read in a test
/// without a device.
pub(super) fn question_about(
    into: &mut [u8; body_bytes],
    us: [u8; 6],
    ours: [u8; 4],
    about: [u8; 4],
) {
    into[0..2].copy_from_slice(&ethernet.to_be_bytes());
    into[2..4].copy_from_slice(&internet.to_be_bytes());
    into[4] = 6;
    into[5] = 4;
    into[6..8].copy_from_slice(&request.to_be_bytes());
    into[8..14].copy_from_slice(&us);
    into[14..18].copy_from_slice(&ours);
    // The hardware address asked about is left zero: that is the whole
    // question. Writing the broadcast address here instead is a common mistake
    // and makes the question read as an answer naming every station.
    into[18..24].copy_from_slice(&[0; 6]);
    into[24..28].copy_from_slice(&about);
}

/// Ask every station on the segment who holds `about`.
#[cfg(not(test))]
pub(super) fn ask(about: [u8; 4]) -> Result<usize, unasked> {
    let Some(ours) = super::own_address::address() else {
        return Err(unasked::no_address_of_ours);
    };

    let mut frame = [0u8; most_frame_bytes];
    match super::published_network_device::with_network_device(|device| {
        let mut body = [0u8; body_bytes];
        question_about(&mut body, device.mac(), ours, about);
        let length = match frame_to(
            &mut frame,
            everyone,
            device.mac(),
            carries_resolution,
            &body,
        ) {
            Ok(length) => length,
            // Unreachable: the body is a fixed 28 bytes and the header 14.
            // Written as a refusal because the alternative is an unwrap on a
            // path nothing would notice going wrong.
            Err(_) => return Err(unasked::device_refused),
        };
        match device.send(&frame[..length]) {
            Ok(()) => Ok(length),
            Err(send_error::still_sending) => Err(unasked::device_refused),
            Err(_) => Err(unasked::device_refused),
        }
    }) {
        Ok(sent) => sent,
        Err(_) => Err(unasked::no_device),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const us: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const ours: [u8; 4] = [10, 0, 2, 15];
    const about: [u8; 4] = [10, 0, 2, 99];

    #[test]
    fn everyone_is_the_all_ones_address() {
        assert_eq!(everyone, [0xff, 0xff, 0xff, 0xff, 0xff, 0xff]);
    }

    #[test]
    fn a_question_names_the_asker_and_the_address_asked_about() {
        let mut body = [0u8; body_bytes];
        question_about(&mut body, us, ours, about);
        assert_eq!(&body[0..2], &[0, 1], "ethernet");
        assert_eq!(&body[2..4], &[0x08, 0x00], "internet");
        assert_eq!(body[4], 6);
        assert_eq!(body[5], 4);
        assert_eq!(&body[6..8], &[0, 1], "a request, not a reply");
        assert_eq!(&body[8..14], &us, "the asker's hardware address");
        assert_eq!(&body[14..18], &ours, "the asker's own address");
        assert_eq!(&body[24..28], &about, "the address asked about");
    }

    #[test]
    fn the_hardware_address_asked_about_is_left_empty() {
        // The whole question. Filling it with the broadcast address makes the
        // frame read as an answer naming every station on the segment.
        let mut body = [0xaau8; body_bytes];
        question_about(&mut body, us, ours, about);
        assert_eq!(&body[18..24], &[0; 6]);
    }

    #[test]
    fn a_question_is_read_back_as_a_question_about_what_was_asked() {
        // Round-tripped through the kernel's own reader, so the layout is
        // checked against the thing that will have to understand it rather
        // than against this test's idea of it.
        use super::super::ethernet_arrival::{addressed, read as read_arrival};

        let mut frame = [0u8; 42];
        frame[0..6].copy_from_slice(&everyone);
        frame[6..12].copy_from_slice(&us);
        frame[12..14].copy_from_slice(&carries_resolution.to_be_bytes());
        let mut body = [0u8; body_bytes];
        question_about(&mut body, us, ours, about);
        frame[14..42].copy_from_slice(&body);

        let seen = read_arrival(&frame, us).expect("a readable frame");
        assert_eq!(seen.carrying, carries_resolution);
        assert_ne!(
            seen.to,
            addressed::to_us,
            "a question is not addressed to us"
        );

        let said = super::super::address_resolution::read(&frame, &seen).expect("a resolution");
        assert_eq!(said.operation, request);
        assert_eq!(said.sender_protocol, ours);
        assert_eq!(said.sender_hardware, us);
    }

    #[test]
    fn every_refusal_has_a_name() {
        for error in [
            unasked::no_device,
            unasked::device_refused,
            unasked::no_address_of_ours,
        ] {
            assert!(!unasked_named(error).is_empty());
        }
    }
}
