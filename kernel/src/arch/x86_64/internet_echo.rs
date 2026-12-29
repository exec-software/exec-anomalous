//! An IPv4 packet that asks to be echoed, and the reading of what comes back.
//!
//! This is the first thing in this kernel that is not about a device. Below it
//! a virtio queue carries bytes; here those bytes mean something, and the
//! meaning is fixed by the internet protocols rather than by anything this
//! project chose. So every field is written at the offset the specification
//! gives it, and the reply is read the same way.
//!
//! An echo request is the smallest useful thing one host can ask another: it
//! needs no connection, no port, and no agreement beyond both ends speaking
//! IPv4. A host that answers one has received a well-formed packet, checked
//! its sums, and routed a reply back, which is a great deal of the stack
//! exercised by one exchange.

use super::internet_checksum::{checksum, verified};

/// The IPv4 header this kernel writes: the fixed twenty bytes, no options.
pub(super) const internet_header_bytes: usize = 20;
/// An ICMP echo header: type, code, sum, identifier, sequence.
pub(super) const echo_header_bytes: usize = 8;
/// The payload. Small, fixed, and recognisable in a reply.
pub(super) const echo_payload_bytes: usize = 16;
pub(super) const echo_bytes: usize = echo_header_bytes + echo_payload_bytes;
/// The whole packet, which is what an Ethernet frame will carry.
pub(super) const packet_bytes: usize = internet_header_bytes + echo_bytes;

/// Field offsets within the IPv4 header.
const version_and_length: usize = 0;
const total_length: usize = 2;
const identification: usize = 4;
const flags_and_offset: usize = 6;
const time_to_live: usize = 8;
const protocol: usize = 9;
const header_checksum: usize = 10;
const source_address: usize = 12;
const destination_address: usize = 16;

/// Field offsets within the ICMP header.
const message_type: usize = 0;
const message_code: usize = 1;
const message_checksum: usize = 2;
const message_identifier: usize = 4;
const message_sequence: usize = 6;

/// The protocol number ICMP carries, and the two message types used here.
const icmp: u8 = 1;
pub(super) const echo_request: u8 = 8;
pub(super) const echo_reply: u8 = 0;

/// What this kernel asked, so a reply can be matched against it rather than
/// merely recognised as a reply to something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct asked {
    pub(super) identifier: u16,
    pub(super) sequence: u16,
}

/// What came back, as the reply itself says it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct answered {
    pub(super) identifier: u16,
    pub(super) sequence: u16,
    /// Whether the payload came back unchanged, which is what "echo" means
    /// and the only part a reply could get wrong while still looking right.
    pub(super) payload_intact: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum echo_error {
    /// The buffer handed over is not long enough for the packet.
    too_short,
    /// The reply is not long enough to hold the headers it claims.
    truncated,
    /// The IPv4 header's own sum does not check.
    header_sum_wrong,
    /// The ICMP message's sum does not check.
    message_sum_wrong,
    /// Not IPv4, or carrying options this kernel does not read.
    not_plain_internet,
    /// Not ICMP.
    not_icmp,
    /// ICMP, but not an echo reply.
    not_an_echo_reply,
    /// An echo reply to something other than what was asked.
    answers_a_different_question,
}

/// Write an echo request from `from` to `to`, and say how long it is.
pub(super) fn request(
    into: &mut [u8],
    from: [u8; 4],
    to: [u8; 4],
    ask: asked,
) -> Result<usize, echo_error> {
    if into.len() < packet_bytes {
        return Err(echo_error::too_short);
    }
    let packet = &mut into[..packet_bytes];
    for byte in packet.iter_mut() {
        *byte = 0;
    }

    // IPv4, five 32-bit words of header, which is the twenty bytes written
    // here and no options.
    packet[version_and_length] = 0x45;
    packet[total_length..total_length + 2].copy_from_slice(&(packet_bytes as u16).to_be_bytes());
    // Nothing here fragments, so the identification may be anything and the
    // "don't fragment" bit says what this kernel would do about a reply that
    // needed to be fragmented, which is nothing.
    packet[identification..identification + 2].copy_from_slice(&ask.identifier.to_be_bytes());
    packet[flags_and_offset] = 0x40;
    // Enough hops for a segment and a gateway, and no more than is useful: a
    // packet this kernel cannot route a reply for should die rather than
    // wander.
    packet[time_to_live] = 64;
    packet[protocol] = icmp;
    packet[source_address..source_address + 4].copy_from_slice(&from);
    packet[destination_address..destination_address + 4].copy_from_slice(&to);
    // The header's sum covers the header alone, with the field zero while it
    // is taken, which it is because the packet was cleared.
    let header_sum = checksum(&packet[..internet_header_bytes]);
    packet[header_checksum..header_checksum + 2].copy_from_slice(&header_sum.to_be_bytes());

    let message = &mut packet[internet_header_bytes..];
    message[message_type] = echo_request;
    message[message_code] = 0;
    message[message_identifier..message_identifier + 2]
        .copy_from_slice(&ask.identifier.to_be_bytes());
    message[message_sequence..message_sequence + 2].copy_from_slice(&ask.sequence.to_be_bytes());
    // A payload that is recognisable when it comes back, and whose every byte
    // differs from its neighbours so a reply that returned the wrong part of
    // it would not look intact.
    for (index, byte) in message[echo_header_bytes..echo_bytes]
        .iter_mut()
        .enumerate()
    {
        *byte = 0x61 + index as u8;
    }
    // ICMP's sum covers the message, header and payload together, unlike
    // IPv4's, which covers only its own header.
    let message_sum = checksum(&message[..echo_bytes]);
    message[message_checksum..message_checksum + 2].copy_from_slice(&message_sum.to_be_bytes());

    Ok(packet_bytes)
}

/// Read a reply, checking it answers what was asked.
///
/// Everything here was written by another host, so each field is checked
/// before the next is read from an offset that depends on it.
pub(super) fn reply(packet: &[u8], ask: asked) -> Result<answered, echo_error> {
    if packet.len() < internet_header_bytes {
        return Err(echo_error::truncated);
    }
    // Version four, and exactly five words of header. A header with options is
    // legal and longer, and reading the message at a fixed offset past it
    // would read the options as a message.
    if packet[version_and_length] != 0x45 {
        return Err(echo_error::not_plain_internet);
    }
    if !verified(&packet[..internet_header_bytes]) {
        return Err(echo_error::header_sum_wrong);
    }
    if packet[protocol] != icmp {
        return Err(echo_error::not_icmp);
    }
    // The header says how long the whole packet is. Trusting the buffer's
    // length instead would read whatever padding a device left after it.
    let claimed = u16::from_be_bytes([packet[total_length], packet[total_length + 1]]) as usize;
    if claimed < internet_header_bytes + echo_header_bytes || claimed > packet.len() {
        return Err(echo_error::truncated);
    }

    let message = &packet[internet_header_bytes..claimed];
    if !verified(message) {
        return Err(echo_error::message_sum_wrong);
    }
    if message[message_type] != echo_reply || message[message_code] != 0 {
        return Err(echo_error::not_an_echo_reply);
    }
    let identifier =
        u16::from_be_bytes([message[message_identifier], message[message_identifier + 1]]);
    let sequence = u16::from_be_bytes([message[message_sequence], message[message_sequence + 1]]);
    // A reply to a different request is a reply, and not an answer. Nothing
    // below this depends on the distinction, but a caller counting answers
    // would otherwise count someone else's.
    if identifier != ask.identifier || sequence != ask.sequence {
        return Err(echo_error::answers_a_different_question);
    }

    let returned = &message[echo_header_bytes..];
    let payload_intact = returned.len() == echo_payload_bytes
        && returned
            .iter()
            .enumerate()
            .all(|(index, byte)| *byte == 0x61 + index as u8);
    Ok(answered {
        identifier,
        sequence,
        payload_intact,
    })
}

/// How a refusal is named in the record the kernel writes.
pub(super) const fn echo_named(error: echo_error) -> &'static str {
    match error {
        echo_error::too_short => "too_short",
        echo_error::truncated => "truncated",
        echo_error::header_sum_wrong => "header_sum_wrong",
        echo_error::message_sum_wrong => "message_sum_wrong",
        echo_error::not_plain_internet => "not_plain_internet",
        echo_error::not_icmp => "not_icmp",
        echo_error::not_an_echo_reply => "not_an_echo_reply",
        echo_error::answers_a_different_question => "answers_a_different_question",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const here: [u8; 4] = [10, 0, 2, 15];
    const there: [u8; 4] = [10, 0, 2, 2];
    const ask: asked = asked {
        identifier: 0x1234,
        sequence: 1,
    };

    /// Turn a request into the reply a correct host would send: swap the
    /// addresses, change the type, and redo both sums.
    fn answer_to(request_bytes: &[u8]) -> [u8; packet_bytes] {
        let mut reply_bytes = [0u8; packet_bytes];
        reply_bytes.copy_from_slice(&request_bytes[..packet_bytes]);
        reply_bytes[source_address..source_address + 4].copy_from_slice(&there);
        reply_bytes[destination_address..destination_address + 4].copy_from_slice(&here);
        reply_bytes[header_checksum..header_checksum + 2].copy_from_slice(&[0, 0]);
        let sum = checksum(&reply_bytes[..internet_header_bytes]);
        reply_bytes[header_checksum..header_checksum + 2].copy_from_slice(&sum.to_be_bytes());

        let message = &mut reply_bytes[internet_header_bytes..];
        message[message_type] = echo_reply;
        message[message_checksum..message_checksum + 2].copy_from_slice(&[0, 0]);
        let sum = checksum(&message[..echo_bytes]);
        message[message_checksum..message_checksum + 2].copy_from_slice(&sum.to_be_bytes());
        reply_bytes
    }

    fn a_request() -> [u8; packet_bytes] {
        let mut bytes = [0xaau8; packet_bytes];
        assert_eq!(request(&mut bytes, here, there, ask), Ok(packet_bytes));
        bytes
    }

    #[test]
    fn a_request_carries_sums_that_check_and_fields_where_they_belong() {
        let bytes = a_request();
        // Both sums, by the same test a receiver applies: a block carrying its
        // own correct sum sums to all ones.
        assert!(verified(&bytes[..internet_header_bytes]));
        assert!(verified(&bytes[internet_header_bytes..]));
        // The header's own fields, at the specification's offsets.
        assert_eq!(bytes[version_and_length], 0x45);
        assert_eq!(&bytes[total_length..total_length + 2], &[0x00, 0x2c]);
        assert_eq!(bytes[protocol], icmp);
        assert_eq!(bytes[time_to_live], 64);
        assert_eq!(&bytes[source_address..source_address + 4], &here);
        assert_eq!(&bytes[destination_address..destination_address + 4], &there);
        // The message's, including the request type rather than the reply's.
        let message = &bytes[internet_header_bytes..];
        assert_eq!(message[message_type], echo_request);
        assert_eq!(message[message_code], 0);
        assert_eq!(
            &message[message_identifier..message_identifier + 2],
            &[0x12, 0x34]
        );
        assert_eq!(
            &message[message_sequence..message_sequence + 2],
            &[0x00, 0x01]
        );
        // 44 bytes: twenty of header, eight of message, sixteen of payload.
        assert_eq!(packet_bytes, 44);
    }

    #[test]
    fn the_ip_sum_covers_the_header_and_the_icmp_sum_covers_the_message() {
        // The two sums cover different things, which is the easiest thing to
        // get wrong here and invisible when wrong. Changing a payload byte
        // must break the message's sum and leave the header's alone.
        let mut bytes = a_request();
        bytes[internet_header_bytes + echo_header_bytes] ^= 0xff;
        assert!(verified(&bytes[..internet_header_bytes]));
        assert!(!verified(&bytes[internet_header_bytes..]));

        // And changing an address must break the header's.
        let mut bytes = a_request();
        bytes[destination_address] ^= 0xff;
        assert!(!verified(&bytes[..internet_header_bytes]));
        assert!(verified(&bytes[internet_header_bytes..]));
    }

    #[test]
    fn a_correct_answer_is_read_back_whole() {
        let answer = answer_to(&a_request());
        assert_eq!(
            reply(&answer, ask),
            Ok(answered {
                identifier: 0x1234,
                sequence: 1,
                payload_intact: true,
            })
        );
    }

    #[test]
    fn a_reply_that_changed_the_payload_is_read_as_not_intact() {
        // Still a valid reply to the right question, so it is not refused --
        // but it did not echo, and the record should not claim it did.
        let mut answer = answer_to(&a_request());
        answer[internet_header_bytes + echo_header_bytes] = 0x00;
        let message = &mut answer[internet_header_bytes..];
        message[message_checksum..message_checksum + 2].copy_from_slice(&[0, 0]);
        let sum = checksum(&message[..echo_bytes]);
        message[message_checksum..message_checksum + 2].copy_from_slice(&sum.to_be_bytes());
        let read = reply(&answer, ask).unwrap();
        assert!(!read.payload_intact);
        assert_eq!(read.sequence, 1);
    }

    #[test]
    fn every_way_a_reply_can_be_wrong_is_refused_and_named() {
        let good = answer_to(&a_request());

        // A damaged header sum, which a receiver would discard silently.
        let mut damaged = good;
        damaged[header_checksum] ^= 0xff;
        assert_eq!(reply(&damaged, ask), Err(echo_error::header_sum_wrong));

        // A damaged message sum, caught separately because the two sums cover
        // different bytes.
        let mut damaged = good;
        damaged[internet_header_bytes + message_checksum] ^= 0xff;
        assert_eq!(reply(&damaged, ask), Err(echo_error::message_sum_wrong));

        // Not IPv4, and IPv4 with options, which is longer than this reads.
        for byte in [0x60, 0x46, 0x00] {
            let mut other = good;
            other[version_and_length] = byte;
            assert_eq!(reply(&other, ask), Err(echo_error::not_plain_internet));
        }

        // A protocol this kernel does not read. The header sum has to be
        // redone or the earlier check catches it first, which would make this
        // test pass for the wrong reason.
        let mut other = good;
        other[protocol] = 6;
        other[header_checksum..header_checksum + 2].copy_from_slice(&[0, 0]);
        let sum = checksum(&other[..internet_header_bytes]);
        other[header_checksum..header_checksum + 2].copy_from_slice(&sum.to_be_bytes());
        assert_eq!(reply(&other, ask), Err(echo_error::not_icmp));

        // An ICMP message that is not an echo reply -- a request, which is
        // what this kernel's own frame looks like coming back to it.
        let mut other = good;
        {
            let message = &mut other[internet_header_bytes..];
            message[message_type] = echo_request;
            message[message_checksum..message_checksum + 2].copy_from_slice(&[0, 0]);
            let sum = checksum(&message[..echo_bytes]);
            message[message_checksum..message_checksum + 2].copy_from_slice(&sum.to_be_bytes());
        }
        assert_eq!(reply(&other, ask), Err(echo_error::not_an_echo_reply));

        // A reply to someone else's question.
        assert_eq!(
            reply(
                &good,
                asked {
                    identifier: 0x1234,
                    sequence: 2
                }
            ),
            Err(echo_error::answers_a_different_question)
        );
        assert_eq!(
            reply(
                &good,
                asked {
                    identifier: 0x9999,
                    sequence: 1
                }
            ),
            Err(echo_error::answers_a_different_question)
        );

        // Shorter than the header, and a header claiming more than arrived.
        assert_eq!(reply(&good[..19], ask), Err(echo_error::truncated));
        let mut lying = good;
        lying[total_length..total_length + 2].copy_from_slice(&999u16.to_be_bytes());
        lying[header_checksum..header_checksum + 2].copy_from_slice(&[0, 0]);
        let sum = checksum(&lying[..internet_header_bytes]);
        lying[header_checksum..header_checksum + 2].copy_from_slice(&sum.to_be_bytes());
        assert_eq!(reply(&lying, ask), Err(echo_error::truncated));
    }

    #[test]
    fn a_buffer_too_short_for_a_request_is_refused_whole() {
        for length in 0..packet_bytes {
            let mut bytes = [0xaau8; packet_bytes];
            assert_eq!(
                request(&mut bytes[..length], here, there, ask),
                Err(echo_error::too_short)
            );
            assert!(bytes.iter().all(|byte| *byte == 0xaa));
        }
    }

    #[test]
    fn every_refusal_is_named_distinctly() {
        let named = [
            echo_error::too_short,
            echo_error::truncated,
            echo_error::header_sum_wrong,
            echo_error::message_sum_wrong,
            echo_error::not_plain_internet,
            echo_error::not_icmp,
            echo_error::not_an_echo_reply,
            echo_error::answers_a_different_question,
        ];
        for (index, error) in named.iter().enumerate() {
            assert!(!echo_named(*error).is_empty());
            for other in &named[index + 1..] {
                assert_ne!(echo_named(*error), echo_named(*other));
            }
        }
    }
}
