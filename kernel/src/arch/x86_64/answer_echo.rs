//! Answering a ping.
//!
//! The same asymmetry [ADR 0340](../../../../docs/adr/0340-answering-when-asked.md)
//! found one layer down: [`super::internet_echo`] can *ask* to be echoed and
//! can read the answer to its own question, and nothing could ever answer
//! somebody else's. This kernel could ping and could not **be** pinged.
//!
//! Being pinged is the first thing anybody does to a machine that is supposed
//! to be on a network, and it is the first end-to-end proof that every layer
//! under it works: a frame addressed to us, carrying a packet addressed to us,
//! carrying a message we understood, answered back along the same path.
//!
//! # What it will not answer
//!
//! A reply is sent to whoever asked, so the refusals matter as much as the
//! answer:
//!
//! - Not a packet this kernel reads, or one whose header sum is wrong. The
//!   header reader decides that, not this module.
//! - Not addressed to us. Answering a packet addressed elsewhere would put
//!   this machine's address on a conversation it is not part of.
//! - Not a control message, or not an echo request. A reply is not a request,
//!   and answering a reply is how two hosts ping each other forever.
//! - **A message whose own checksum is wrong.** The header sum covers the
//!   header alone; a corrupt body passes it. Echoing a payload back without
//!   checking it would make this kernel a willing repeater of corruption, and
//!   the sender would see its own damaged bytes confirmed.

use super::internet_checksum::{checksum, verified};
use super::internet_header;

/// The protocol number of the control messages this answers.
pub(super) const control_messages: u8 = 1;
/// A request to be echoed, and the answer to one.
const echo_request: u8 = 8;
const echo_reply: u8 = 0;
/// Type, code, sum, identifier, sequence.
const message_header_bytes: usize = 8;
/// What a reply may carry back, beyond which there is no room to answer. A
/// request longer than this is refused rather than answered in part: a partial
/// echo is a wrong answer, not a small one.
pub(super) const most_payload_bytes: usize = 256;

/// Why no echo was answered. None of these is a fault in this kernel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum unanswered {
    /// The packet could not be read as one, header sum included.
    not_a_packet(internet_header::header_error),
    /// Carrying something other than control messages.
    not_a_control_message,
    /// Addressed to another host.
    not_addressed_to_us,
    /// This kernel holds no address, so nothing is addressed to it.
    no_address_of_ours,
    /// Too short to hold a control message at all.
    too_short,
    /// A reply, or some other control message. Answering a reply is how two
    /// hosts ping each other forever.
    not_an_echo_request,
    /// The message's own sum is wrong. The header's sum does not cover it.
    sum_wrong,
    /// More payload than a reply can carry back.
    too_much_payload,
    /// The buffer could not hold the reply.
    no_room,
}

/// What was answered, for a caller that wants to say so.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct answered {
    /// How many bytes of the buffer the reply occupies.
    pub(super) packet_bytes: usize,
    /// Who it goes back to.
    pub(super) to: [u8; 4],
    /// The identifier and sequence echoed back, which is how the asker
    /// recognises its own question.
    pub(super) identifier: u16,
    pub(super) sequence: u16,
    pub(super) payload_bytes: usize,
}

/// Answer the echo request in `packet`, or say why there is none to answer.
pub(super) fn answer_for(
    into: &mut [u8],
    packet: &[u8],
    our_address: [u8; 4],
    identity: u16,
) -> Result<answered, unanswered> {
    if our_address == [0, 0, 0, 0] {
        return Err(unanswered::no_address_of_ours);
    }
    let head = internet_header::read(packet).map_err(unanswered::not_a_packet)?;
    if head.protocol != control_messages {
        return Err(unanswered::not_a_control_message);
    }
    if head.to != our_address {
        return Err(unanswered::not_addressed_to_us);
    }

    let Some(message) = packet.get(head.payload_at..head.payload_at + head.payload_bytes) else {
        return Err(unanswered::too_short);
    };
    if message.len() < message_header_bytes {
        return Err(unanswered::too_short);
    }
    if message[0] != echo_request {
        return Err(unanswered::not_an_echo_request);
    }
    // Checked before anything is echoed. The header's sum covers the header
    // alone, so a corrupt body arrives looking perfectly well.
    if !verified(message) {
        return Err(unanswered::sum_wrong);
    }

    let payload = &message[message_header_bytes..];
    if payload.len() > most_payload_bytes {
        return Err(unanswered::too_much_payload);
    }
    let identifier = u16::from_be_bytes([message[4], message[5]]);
    let sequence = u16::from_be_bytes([message[6], message[7]]);

    // Build the message first: its sum covers itself, so it has to be whole
    // before the header that carries it can say how long it is.
    let mut answer = [0u8; message_header_bytes + most_payload_bytes];
    let answer_bytes = message_header_bytes + payload.len();
    answer[0] = echo_reply;
    // Code, and the sum's own two bytes, stay zero while the sum is taken.
    answer[4..8].copy_from_slice(&message[4..8]);
    answer[message_header_bytes..answer_bytes].copy_from_slice(payload);
    let sum = checksum(&answer[..answer_bytes]);
    answer[2..4].copy_from_slice(&sum.to_be_bytes());

    let header_bytes = internet_header::write(
        into,
        our_address,
        head.from,
        control_messages,
        answer_bytes,
        identity,
    )
    .map_err(|_| unanswered::no_room)?;
    let packet_bytes = header_bytes + answer_bytes;
    let Some(room) = into.get_mut(header_bytes..packet_bytes) else {
        return Err(unanswered::no_room);
    };
    room.copy_from_slice(&answer[..answer_bytes]);

    Ok(answered {
        packet_bytes,
        to: head.from,
        identifier,
        sequence,
        payload_bytes: payload.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ours: [u8; 4] = [10, 0, 2, 15];
    const theirs: [u8; 4] = [10, 0, 2, 2];

    /// A request from `from` to `to`, carrying `payload`.
    fn request(from: [u8; 4], to: [u8; 4], protocol: u8, payload: &[u8]) -> [u8; 320] {
        let mut message = [0u8; 64];
        let message_bytes = message_header_bytes + payload.len();
        message[0] = echo_request;
        message[4..6].copy_from_slice(&0xbeefu16.to_be_bytes());
        message[6..8].copy_from_slice(&7u16.to_be_bytes());
        message[message_header_bytes..message_bytes].copy_from_slice(payload);
        let sum = checksum(&message[..message_bytes]);
        message[2..4].copy_from_slice(&sum.to_be_bytes());

        let mut packet = [0u8; 320];
        let header = internet_header::write(&mut packet, from, to, protocol, message_bytes, 1)
            .expect("a header");
        packet[header..header + message_bytes].copy_from_slice(&message[..message_bytes]);
        packet
    }

    #[test]
    fn a_request_to_us_is_answered_back_to_the_asker() {
        let asked = request(theirs, ours, control_messages, b"abcdefgh");
        let mut reply = [0u8; 320];
        let said = answer_for(&mut reply, &asked, ours, 1).expect("an answer");

        assert_eq!(said.to, theirs, "back to whoever asked");
        assert_eq!(said.identifier, 0xbeef);
        assert_eq!(said.sequence, 7);
        assert_eq!(said.payload_bytes, 8);

        // The reply is a readable packet from us to them.
        let head = internet_header::read(&reply[..said.packet_bytes]).expect("a readable reply");
        assert_eq!(head.from, ours);
        assert_eq!(head.to, theirs);
        assert_eq!(head.protocol, control_messages);

        let message = &reply[head.payload_at..head.payload_at + head.payload_bytes];
        assert_eq!(message[0], echo_reply, "a reply, not another request");
        assert_eq!(message[1], 0, "no code");
        assert_eq!(
            &message[4..8],
            &asked[24..28],
            "identifier and sequence echoed"
        );
        assert_eq!(
            &message[message_header_bytes..],
            b"abcdefgh",
            "the payload came back"
        );
    }

    #[test]
    fn the_reply_carries_a_sum_that_checks_out() {
        // The asker verifies this. A reply whose sum is wrong is a reply the
        // asker throws away, which looks exactly like no reply at all.
        let asked = request(theirs, ours, control_messages, b"payload!");
        let mut reply = [0u8; 320];
        let said = answer_for(&mut reply, &asked, ours, 1).expect("an answer");
        let head = internet_header::read(&reply[..said.packet_bytes]).expect("a reply");
        let message = &reply[head.payload_at..head.payload_at + head.payload_bytes];
        assert!(verified(message), "the message's own sum");
        assert!(verified(&reply[..20]), "and the header's");
    }

    #[test]
    fn a_payload_of_every_length_comes_back_whole() {
        for length in 0..48usize {
            let body: [u8; 48] = core::array::from_fn(|index| index as u8);
            let asked = request(theirs, ours, control_messages, &body[..length]);
            let mut reply = [0u8; 320];
            let said = answer_for(&mut reply, &asked, ours, 1).expect("an answer");
            assert_eq!(said.payload_bytes, length, "{length} bytes");
            let head = internet_header::read(&reply[..said.packet_bytes]).expect("a reply");
            let message = &reply[head.payload_at..head.payload_at + head.payload_bytes];
            assert_eq!(
                &message[message_header_bytes..],
                &body[..length],
                "{length} bytes"
            );
        }
    }

    #[test]
    fn a_packet_addressed_elsewhere_is_not_answered() {
        // Answering it would put this machine's address on a conversation it
        // is not part of.
        let asked = request(theirs, [10, 0, 2, 99], control_messages, b"not ours");
        let mut reply = [0u8; 320];
        assert_eq!(
            answer_for(&mut reply, &asked, ours, 1),
            Err(unanswered::not_addressed_to_us)
        );
    }

    #[test]
    fn nothing_is_answered_without_an_address_of_our_own() {
        let asked = request(theirs, [0, 0, 0, 0], control_messages, b"nobody");
        let mut reply = [0u8; 320];
        assert_eq!(
            answer_for(&mut reply, &asked, [0, 0, 0, 0], 1),
            Err(unanswered::no_address_of_ours)
        );
    }

    #[test]
    fn a_packet_carrying_something_else_is_not_answered() {
        for protocol in [6u8, 17, 2, 0] {
            let asked = request(theirs, ours, protocol, b"elsewhere");
            let mut reply = [0u8; 320];
            assert_eq!(
                answer_for(&mut reply, &asked, ours, 1),
                Err(unanswered::not_a_control_message),
                "protocol {protocol}"
            );
        }
    }

    #[test]
    fn a_reply_is_never_answered() {
        // Answering a reply is how two hosts ping each other forever.
        let mut asked = request(theirs, ours, control_messages, b"a reply!");
        asked[20] = echo_reply;
        // Re-sum, so this is refused for being a reply and not for its sum.
        let message_bytes = message_header_bytes + 8;
        asked[22..24].copy_from_slice(&[0, 0]);
        let sum = checksum(&asked[20..20 + message_bytes]);
        asked[22..24].copy_from_slice(&sum.to_be_bytes());
        let mut reply = [0u8; 320];
        assert_eq!(
            answer_for(&mut reply, &asked, ours, 1),
            Err(unanswered::not_an_echo_request)
        );
    }

    #[test]
    fn a_message_whose_own_sum_is_wrong_is_not_echoed() {
        // THE refusal that is easy to leave out: the header's sum covers the
        // header alone, so a corrupt body arrives looking perfectly well. Echo
        // it back and this kernel confirms the sender's own damaged bytes.
        let mut asked = request(theirs, ours, control_messages, b"corrupt!");
        asked[20 + message_header_bytes] ^= 0xff;
        let mut reply = [0u8; 320];
        assert_eq!(
            answer_for(&mut reply, &asked, ours, 1),
            Err(unanswered::sum_wrong)
        );

        // And the header still reads: nothing above noticed.
        assert!(
            internet_header::read(&asked).is_ok(),
            "the header is untouched"
        );
    }

    #[test]
    fn a_packet_too_short_for_a_message_is_refused() {
        let mut packet = [0u8; 320];
        for short in 0..message_header_bytes {
            let header =
                internet_header::write(&mut packet, theirs, ours, control_messages, short, 1)
                    .expect("a header");
            let mut reply = [0u8; 320];
            let result = answer_for(&mut reply, &packet[..header + short], ours, 1);
            assert_eq!(result, Err(unanswered::too_short), "{short} bytes");
        }
    }

    #[test]
    fn a_buffer_too_small_for_the_reply_is_refused_rather_than_truncated() {
        let asked = request(theirs, ours, control_messages, b"abcdefgh");
        let whole = 20 + message_header_bytes + 8;
        for room in 0..whole {
            let mut reply = [0u8; 320];
            assert_eq!(
                answer_for(&mut reply[..room], &asked, ours, 1),
                Err(unanswered::no_room),
                "{room} bytes"
            );
        }
        let mut exact = [0u8; 320];
        assert!(answer_for(&mut exact[..whole], &asked, ours, 1).is_ok());
    }
}
