//! Answering when another host asks who holds our address.
//!
//! [`super::address_resolution`] reads, and says why it does not write: *"a
//! kernel that answers other hosts' questions is a decision about what this
//! machine presents to a segment -- not something to slip in alongside a
//! reader."* This is that decision, kept where it can be seen.
//!
//! Until now this kernel could ask who holds an address and could learn the
//! answer, but **nothing on the segment could ever find it**. A host that
//! never answers is a host nothing can send a first frame to: every peer's
//! stack asks before it sends, gets nothing, and gives up. Asking is how you
//! reach others; answering is how others reach you, and only one of the two
//! was built.
//!
//! # What it will not claim
//!
//! An answer is an assertion that **this machine holds that address**, sent to
//! a stranger. So it is refused unless every one of these holds:
//!
//! - It is a request. A reply is somebody else's answer, and answering an
//!   answer is how two hosts talk forever.
//! - This kernel has an address at all. With none, any claim would be a lie,
//!   and claiming `0.0.0.0` would be a lie about a reserved address.
//! - The address asked about is ours. Answering for an address we do not hold
//!   is how one machine takes another's traffic.
//! - The asker is not us. A request that came from our own hardware address is
//!   our own question arriving back, and answering it is a loop.

use super::address_resolution::{request, resolution};
use super::ethernet_arrival;
use super::send_to_neighbour::frame_to;
use super::virtio_network_frame::frame_error;

/// The body of a resolution message: two lengths, an operation, two pairs.
const body_bytes: usize = 28;
/// Ethernet, and IPv4.
const over_ethernet: u16 = 1;
const about_internet: u16 = 0x0800;
const hardware_bytes: u8 = 6;
const protocol_bytes: u8 = 4;
/// A reply: I hold it, and here is where to send.
const reply: u16 = 2;

/// Why no answer was sent. Every one of these is a refusal to claim an
/// address, and none is a fault.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum unanswered {
    /// A reply, or an operation this does not know. Answering an answer is how
    /// two hosts talk forever.
    not_a_request,
    /// This kernel holds no address, so it has nothing to claim.
    no_address_of_ours,
    /// The question is about an address this machine does not hold.
    not_about_us,
    /// Our own question, arriving back at us.
    our_own_question,
    /// The buffer could not hold a reply.
    no_room(frame_error),
}

/// Build the answer to `said`, or say why there is none.
///
/// Returns how many bytes of `into` the reply occupies: a whole frame, header
/// included, ready to hand to a device.
pub(super) fn answer_for(
    into: &mut [u8],
    said: &resolution,
    our_mac: [u8; 6],
    our_address: [u8; 4],
) -> Result<usize, unanswered> {
    if said.operation != request {
        return Err(unanswered::not_a_request);
    }
    // Checked before the target is compared, so that a question about
    // 0.0.0.0 arriving while we hold no address is refused as "we have no
    // address" and not as a match.
    if our_address == [0, 0, 0, 0] {
        return Err(unanswered::no_address_of_ours);
    }
    if said.target_protocol != our_address {
        return Err(unanswered::not_about_us);
    }
    if said.sender_hardware == our_mac {
        return Err(unanswered::our_own_question);
    }

    let mut body = [0u8; body_bytes];
    body[0..2].copy_from_slice(&over_ethernet.to_be_bytes());
    body[2..4].copy_from_slice(&about_internet.to_be_bytes());
    body[4] = hardware_bytes;
    body[5] = protocol_bytes;
    body[6..8].copy_from_slice(&reply.to_be_bytes());
    // We are the sender of a reply, and the asker is its target: the two pairs
    // swap round. Sending a reply with the pairs as they arrived would answer
    // the asker with its own address.
    body[8..14].copy_from_slice(&our_mac);
    body[14..18].copy_from_slice(&our_address);
    body[18..24].copy_from_slice(&said.sender_hardware);
    body[24..28].copy_from_slice(&said.sender_protocol);

    // To the asker, not to the broadcast address: it named itself, and a
    // segment does not need to hear an answer to somebody else's question.
    frame_to(
        into,
        said.sender_hardware,
        our_mac,
        ethernet_arrival::address_resolution,
        &body,
    )
    .map_err(unanswered::no_room)
}

#[cfg(test)]
mod tests {
    use super::*;

    const us: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const them: [u8; 6] = [0x52, 0x54, 0x00, 0xaa, 0xbb, 0xcc];
    const ours: [u8; 4] = [10, 0, 2, 15];
    const theirs: [u8; 4] = [10, 0, 2, 2];

    fn asking_about(target: [u8; 4]) -> resolution {
        resolution {
            operation: request,
            sender_hardware: them,
            sender_protocol: theirs,
            target_hardware: [0; 6],
            target_protocol: target,
        }
    }

    #[test]
    fn a_question_about_our_address_is_answered_to_the_asker() {
        let mut frame = [0u8; 64];
        let length = answer_for(&mut frame, &asking_about(ours), us, ours).expect("an answer");
        assert_eq!(length, 14 + body_bytes);

        // To the asker, from us, carrying resolution.
        assert_eq!(&frame[0..6], &them, "addressed to whoever asked");
        assert_eq!(&frame[6..12], &us);
        assert_eq!(
            u16::from_be_bytes([frame[12], frame[13]]),
            ethernet_arrival::address_resolution
        );

        let body = &frame[14..14 + body_bytes];
        assert_eq!(u16::from_be_bytes([body[6], body[7]]), reply);
        // The pairs swap: we are the sender, the asker is the target. Left as
        // they arrived, this would answer the asker with its own address.
        assert_eq!(&body[8..14], &us, "we are the sender of a reply");
        assert_eq!(&body[14..18], &ours);
        assert_eq!(&body[18..24], &them, "the asker is its target");
        assert_eq!(&body[24..28], &theirs);
    }

    #[test]
    fn the_answer_says_ethernet_and_internet_with_their_lengths() {
        let mut frame = [0u8; 64];
        answer_for(&mut frame, &asking_about(ours), us, ours).expect("an answer");
        let body = &frame[14..14 + body_bytes];
        assert_eq!(u16::from_be_bytes([body[0], body[1]]), over_ethernet);
        assert_eq!(u16::from_be_bytes([body[2], body[3]]), about_internet);
        assert_eq!(body[4], hardware_bytes);
        assert_eq!(body[5], protocol_bytes);
    }

    #[test]
    fn a_reply_is_never_answered() {
        // Answering an answer is how two hosts talk forever.
        let mut frame = [0u8; 64];
        let mut said = asking_about(ours);
        said.operation = 2;
        assert_eq!(
            answer_for(&mut frame, &said, us, ours),
            Err(unanswered::not_a_request)
        );
        for operation in [0u16, 3, 4, 0xffff] {
            said.operation = operation;
            assert_eq!(
                answer_for(&mut frame, &said, us, ours),
                Err(unanswered::not_a_request),
                "operation {operation}"
            );
        }
    }

    #[test]
    fn nothing_is_claimed_without_an_address_of_our_own() {
        // Including a question about 0.0.0.0, which would otherwise match the
        // unassigned address and have this kernel claim a reserved one.
        let mut frame = [0u8; 64];
        for target in [ours, [0, 0, 0, 0], theirs] {
            assert_eq!(
                answer_for(&mut frame, &asking_about(target), us, [0, 0, 0, 0]),
                Err(unanswered::no_address_of_ours),
                "target {target:?}"
            );
        }
    }

    #[test]
    fn a_question_about_another_address_is_not_answered() {
        // Answering for an address we do not hold is how one machine takes
        // another's traffic.
        let mut frame = [0u8; 64];
        for target in [theirs, [10, 0, 2, 16], [192, 168, 1, 1], [0, 0, 0, 0]] {
            assert_eq!(
                answer_for(&mut frame, &asking_about(target), us, ours),
                Err(unanswered::not_about_us),
                "target {target:?}"
            );
        }
    }

    #[test]
    fn our_own_question_arriving_back_is_not_answered() {
        let mut frame = [0u8; 64];
        let mut said = asking_about(ours);
        said.sender_hardware = us;
        assert_eq!(
            answer_for(&mut frame, &said, us, ours),
            Err(unanswered::our_own_question)
        );
    }

    #[test]
    fn a_buffer_too_small_for_a_reply_is_refused_rather_than_truncated() {
        for room in 0..(14 + body_bytes) {
            let mut frame = [0u8; 14 + body_bytes];
            let result = answer_for(&mut frame[..room], &asking_about(ours), us, ours);
            assert!(result.is_err(), "{room} bytes should not hold a reply");
        }
        let mut exact = [0u8; 14 + body_bytes];
        assert!(answer_for(&mut exact, &asking_about(ours), us, ours).is_ok());
    }

    #[test]
    fn an_asker_with_no_address_of_its_own_is_still_answered() {
        // A host checking whether an address is already taken sends a request
        // with no sender address. Refusing it would make this kernel invisible
        // to exactly the check that is looking for it.
        let mut frame = [0u8; 64];
        let mut said = asking_about(ours);
        said.sender_protocol = [0, 0, 0, 0];
        let length = answer_for(&mut frame, &said, us, ours).expect("an answer");
        assert_eq!(length, 14 + body_bytes);
        assert_eq!(&frame[0..6], &them, "answered to its hardware address");
    }
}
