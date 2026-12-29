//! Who holds an address on this segment.
//!
//! The one question that needs nothing agreed first, and the reason it is the
//! first protocol here: no address of our own, no server, nothing above the
//! frame. A host asks who holds an address and the holder answers with its
//! hardware address, which is what a frame to that host has to be sent to.
//!
//! Reading only. Writing a request already exists next door, and a kernel that
//! answers other hosts' questions is a decision about what this machine
//! presents to a segment -- not something to slip in alongside a reader.
//!
//! The sender is named **twice**, once in the frame's header and once in this
//! body, and the two can legitimately differ: a host may answer on another's
//! behalf. So this reports what the body says and leaves the comparison to a
//! caller who knows what it asked.

use super::ethernet_arrival::arrival;

/// A request: who holds this address?
pub(super) const request: u16 = 1;
/// A reply: I do, and here is where to send to.
pub(super) const reply: u16 = 2;

/// Ethernet, and IPv4: the only pair this reads.
const over_ethernet: u16 = 1;
const about_internet: u16 = 0x0800;
const hardware_bytes: u8 = 6;
const protocol_bytes: u8 = 4;

/// The body: two lengths, an operation, and two pairs of addresses.
pub(super) const body_bytes: usize = 28;

/// What a resolution message says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct resolution {
    /// A request or a reply.
    pub(super) operation: u16,
    /// Who sent it, as the body names them.
    pub(super) sender_hardware: [u8; 6],
    pub(super) sender_protocol: [u8; 4],
    /// Who it is about. In a request the hardware address is what is being
    /// asked for and arrives empty, which is not a fault and is why it is
    /// reported as it stands rather than refused.
    pub(super) target_hardware: [u8; 6],
    pub(super) target_protocol: [u8; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum resolution_error {
    /// The frame does not carry resolution at all.
    not_resolution,
    /// Shorter than a body.
    too_short,
    /// About some other pair of protocols. Refused rather than read, because
    /// the addresses are at different offsets for a different pair and
    /// reading them where IPv4 keeps them would report somebody else's bytes
    /// as an address.
    not_ethernet_and_internet,
    /// The lengths in the body disagree with the pair it named. A message that
    /// says Ethernet and then says its addresses are four bytes long is one
    /// no reading of can be trusted.
    lengths_disagree,
    /// Neither a request nor a reply.
    unknown_operation,
}

pub(super) const fn resolution_named(error: resolution_error) -> &'static str {
    match error {
        resolution_error::not_resolution => "not_resolution",
        resolution_error::too_short => "too_short",
        resolution_error::not_ethernet_and_internet => "not_ethernet_and_internet",
        resolution_error::lengths_disagree => "lengths_disagree",
        resolution_error::unknown_operation => "unknown_operation",
    }
}

/// Read the body of an arriving frame as a resolution message.
///
/// Takes the frame and what was read of it, rather than a slice, so that the
/// caller cannot hand in a body from one frame and a header from another.
pub(super) fn read(frame: &[u8], seen: &arrival) -> Result<resolution, resolution_error> {
    if seen.carrying != super::ethernet_arrival::address_resolution {
        return Err(resolution_error::not_resolution);
    }
    let Some(body) = frame.get(seen.body_at..seen.body_at + seen.body_bytes) else {
        return Err(resolution_error::too_short);
    };
    if body.len() < body_bytes {
        return Err(resolution_error::too_short);
    }

    let hardware = u16::from_be_bytes([body[0], body[1]]);
    let protocol = u16::from_be_bytes([body[2], body[3]]);
    if hardware != over_ethernet || protocol != about_internet {
        return Err(resolution_error::not_ethernet_and_internet);
    }
    // The pair is named and then its lengths are given again. Checking both is
    // what makes the offsets below the right offsets.
    if body[4] != hardware_bytes || body[5] != protocol_bytes {
        return Err(resolution_error::lengths_disagree);
    }

    let operation = u16::from_be_bytes([body[6], body[7]]);
    if operation != request && operation != reply {
        return Err(resolution_error::unknown_operation);
    }

    let mut sender_hardware = [0u8; 6];
    let mut sender_protocol = [0u8; 4];
    let mut target_hardware = [0u8; 6];
    let mut target_protocol = [0u8; 4];
    sender_hardware.copy_from_slice(&body[8..14]);
    sender_protocol.copy_from_slice(&body[14..18]);
    target_hardware.copy_from_slice(&body[18..24]);
    target_protocol.copy_from_slice(&body[24..28]);

    Ok(resolution {
        operation,
        sender_hardware,
        sender_protocol,
        target_hardware,
        target_protocol,
    })
}

#[cfg(test)]
mod tests {
    use super::super::ethernet_arrival::{self, addressed};
    use super::*;

    const us: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const gateway: [u8; 6] = [0x52, 0x55, 0x0a, 0x00, 0x02, 0x02];
    const ours: [u8; 4] = [10, 0, 2, 15];
    const theirs: [u8; 4] = [10, 0, 2, 2];

    /// A reply from the gateway, in a frame addressed to us.
    fn answer() -> [u8; 42] {
        let mut out = [0u8; 42];
        out[..6].copy_from_slice(&us);
        out[6..12].copy_from_slice(&gateway);
        out[12..14].copy_from_slice(&ethernet_arrival::address_resolution.to_be_bytes());
        let body = &mut out[14..];
        body[0..2].copy_from_slice(&[0, 1]);
        body[2..4].copy_from_slice(&[0x08, 0x00]);
        body[4] = 6;
        body[5] = 4;
        body[6..8].copy_from_slice(&reply.to_be_bytes());
        body[8..14].copy_from_slice(&gateway);
        body[14..18].copy_from_slice(&theirs);
        body[18..24].copy_from_slice(&us);
        body[24..28].copy_from_slice(&ours);
        out
    }

    fn read_answer(bytes: &[u8]) -> Result<resolution, resolution_error> {
        let seen = ethernet_arrival::read(bytes, us).expect("a frame");
        read(bytes, &seen)
    }

    #[test]
    fn a_reply_names_who_holds_the_address_that_was_asked_about() {
        let bytes = answer();
        let seen = ethernet_arrival::read(&bytes, us).unwrap();
        assert_eq!(seen.to, addressed::to_us);
        let said = read(&bytes, &seen).unwrap();
        assert_eq!(said.operation, reply);
        // The whole reason for asking: the hardware address of the host that
        // holds 10.0.2.2.
        assert_eq!(said.sender_protocol, theirs);
        assert_eq!(said.sender_hardware, gateway);
        assert_eq!(said.target_protocol, ours);
        assert_eq!(said.target_hardware, us);
    }

    #[test]
    fn a_frame_carrying_something_else_is_not_read_as_resolution() {
        let mut bytes = answer();
        bytes[12..14].copy_from_slice(&ethernet_arrival::internet.to_be_bytes());
        assert_eq!(read_answer(&bytes), Err(resolution_error::not_resolution));
    }

    #[test]
    fn another_pair_of_protocols_is_refused_rather_than_read() {
        // The addresses sit at different offsets for a different pair, so
        // reading them where IPv4 keeps them would report somebody else's
        // bytes as an address.
        let mut bytes = answer();
        bytes[16..18].copy_from_slice(&[0x86, 0xdd]);
        assert_eq!(
            read_answer(&bytes),
            Err(resolution_error::not_ethernet_and_internet)
        );
    }

    #[test]
    fn lengths_that_disagree_with_the_pair_are_refused() {
        for (at, wrong) in [(18usize, 4u8), (19, 6)] {
            let mut bytes = answer();
            bytes[at] = wrong;
            assert_eq!(
                read_answer(&bytes),
                Err(resolution_error::lengths_disagree),
                "byte {at} set to {wrong}"
            );
        }
    }

    #[test]
    fn an_operation_that_is_neither_question_nor_answer_is_refused() {
        for operation in [0u16, 3, 4, 0xffff] {
            let mut bytes = answer();
            bytes[20..22].copy_from_slice(&operation.to_be_bytes());
            assert_eq!(
                read_answer(&bytes),
                Err(resolution_error::unknown_operation),
                "operation {operation}"
            );
        }
    }

    #[test]
    fn a_request_is_read_with_the_target_hardware_address_left_empty() {
        // What is being asked for cannot also be stated, so an empty target
        // hardware address is the normal shape of a question and not a fault.
        let mut bytes = answer();
        bytes[20..22].copy_from_slice(&request.to_be_bytes());
        bytes[32..38].copy_from_slice(&[0; 6]);
        let said = read_answer(&bytes).unwrap();
        assert_eq!(said.operation, request);
        assert_eq!(said.target_hardware, [0; 6]);
    }

    #[test]
    fn a_body_shorter_than_the_message_is_refused() {
        let bytes = answer();
        for length in 14..14 + body_bytes {
            assert_eq!(
                read_answer(&bytes[..length]),
                Err(resolution_error::too_short),
                "{length} bytes"
            );
        }
        assert!(read_answer(&bytes[..14 + body_bytes]).is_ok());
    }

    #[test]
    fn the_body_may_name_a_sender_the_header_does_not() {
        // Answering on another host's behalf is legitimate, so the reader
        // reports both and refuses neither. A caller that wants them to agree
        // is the one that has to say so.
        let mut bytes = answer();
        let proxy = [0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff];
        bytes[6..12].copy_from_slice(&proxy);
        let seen = ethernet_arrival::read(&bytes, us).unwrap();
        let said = read(&bytes, &seen).unwrap();
        assert_eq!(seen.from, proxy);
        assert_eq!(said.sender_hardware, gateway);
    }

    #[test]
    fn every_refusal_is_named_distinctly_and_reachable() {
        let named = [
            resolution_named(resolution_error::not_resolution),
            resolution_named(resolution_error::too_short),
            resolution_named(resolution_error::not_ethernet_and_internet),
            resolution_named(resolution_error::lengths_disagree),
            resolution_named(resolution_error::unknown_operation),
        ];
        for (index, one) in named.iter().enumerate() {
            assert!(!one.is_empty());
            for other in &named[index + 1..] {
                assert_ne!(one, other);
            }
        }
    }
}
