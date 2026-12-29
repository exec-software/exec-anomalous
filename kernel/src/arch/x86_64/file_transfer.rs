//! Reading a file from a server, one block at a time.
//!
//! This is the simplest file transfer there is, and it is here because it is
//! the first exchange where a server sends *this kernel* data that this kernel
//! did not ask the shape of. Everything before it either sent bytes and looked
//! for an answer, or read an answer whose every field was one it had written
//! moments earlier. A transfer is the other direction: the server decides how
//! many blocks there are and what is in them, and the kernel's job is to read
//! what arrives and say so.
//!
//! That makes it the first real check of the inbound sum. [ADR 0321] proved
//! the outbound pseudo-header by a server answering at all; nothing yet has
//! checked a sum computed by somebody else over bytes this kernel never saw
//! before. Each block that arrives carries one.
//!
//! [ADR 0321]: ../../../../docs/adr/0321-ask-the-segment-for-an-address.md
//!
//! The one thing about this protocol that catches people out is in
//! [`transfer::port`]: the server does not answer from the port it was asked
//! on.

use super::internet_udp::received;

/// The port a server is asked on, and the only thing ever sent there.
pub(super) const request_port: u16 = 69;

/// The most data a block carries. A block shorter than this is the last one,
/// which is how a transfer ends: there is no length field anywhere.
pub(super) const block_bytes: usize = 512;

/// Operations.
const read_request: u16 = 1;
const data: u16 = 3;
const acknowledge: u16 = 4;
const failure: u16 = 5;

const operation: usize = 0;
const block_number: usize = 2;
const payload: usize = 4;

/// The header of a block, which is also the whole of an acknowledgement.
pub(super) const header_bytes: usize = 4;

/// What went wrong.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum transfer_error {
    /// The buffer is too small for the message.
    too_short,
    /// The reply is shorter than a header.
    truncated,
    /// The reply is some operation other than a block of data.
    not_a_block,
    /// The server reported an error. This is a real answer and a different
    /// one from silence: the file is not coming.
    refused,
    /// A block out of order. The server numbers them from one and sends the
    /// next only once the previous is acknowledged, so a gap means a block
    /// was lost rather than reordered.
    wrong_block,
    /// A block carrying more data than a block may.
    overlong_block,
    /// The file is longer than there is room for.
    no_room,
}

/// A transfer in progress.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct transfer {
    /// The block most recently taken, counting from zero before any arrive.
    pub(super) block: u16,
    /// How many bytes of the file have been read.
    pub(super) read: usize,
    /// Whether the last block has been seen.
    pub(super) complete: bool,
    /// Where to send acknowledgements.
    ///
    /// **The server does not answer from the port it was asked on.** It picks
    /// a fresh one for each transfer and expects the rest of the conversation
    /// there, which is how it tells concurrent transfers apart. A client that
    /// keeps acknowledging to the port it sent the request to is talking to
    /// the part of the server that hands out transfers, not to its own, and
    /// the transfer stalls. So the port is learned from the first block rather
    /// than assumed, in exactly the way the gateway's hardware address is.
    pub(super) port: u16,
    /// Whether a block has been seen, and so whether `port` means anything.
    pub(super) started: bool,
}

impl transfer {
    pub(super) fn new() -> Self {
        Self {
            block: 0,
            read: 0,
            complete: false,
            port: 0,
            started: false,
        }
    }
}

/// Write a request to read a file.
///
/// The mode is `octet`, which means the bytes arrive as they are. The only
/// other mode in common use rewrites line endings, which would corrupt
/// anything that is not text and is not what a kernel wants of a file.
pub(super) fn request(into: &mut [u8], name: &[u8]) -> Result<usize, transfer_error> {
    const mode: &[u8] = b"octet";
    let whole = 2 + name.len() + 1 + mode.len() + 1;
    if into.len() < whole {
        return Err(transfer_error::too_short);
    }
    into[operation..operation + 2].copy_from_slice(&read_request.to_be_bytes());
    let mut at = 2;
    into[at..at + name.len()].copy_from_slice(name);
    at += name.len();
    // Both strings are terminated, and the terminator is what separates them:
    // there is no length anywhere in this request.
    into[at] = 0;
    at += 1;
    into[at..at + mode.len()].copy_from_slice(mode);
    at += mode.len();
    into[at] = 0;
    Ok(whole)
}

/// Write an acknowledgement of a block.
pub(super) fn acknowledgement(into: &mut [u8], block: u16) -> Result<usize, transfer_error> {
    if into.len() < header_bytes {
        return Err(transfer_error::too_short);
    }
    into[operation..operation + 2].copy_from_slice(&acknowledge.to_be_bytes());
    into[block_number..block_number + 2].copy_from_slice(&block.to_be_bytes());
    Ok(header_bytes)
}

/// Take a block, appending its data to `file`.
///
/// `arrived` is the datagram as UDP read it, which is where the port the
/// server chose comes from.
pub(super) fn take(
    going: &mut transfer,
    arrived: &received,
    message: &[u8],
    file: &mut [u8],
) -> Result<usize, transfer_error> {
    if message.len() < header_bytes {
        return Err(transfer_error::truncated);
    }
    let what = u16::from_be_bytes([message[operation], message[operation + 1]]);
    // An error is told apart from anything else that is not a block, because
    // it means the file is not coming and waiting longer will not help.
    if what == failure {
        return Err(transfer_error::refused);
    }
    if what != data {
        return Err(transfer_error::not_a_block);
    }

    let numbered = u16::from_be_bytes([message[block_number], message[block_number + 1]]);
    // Blocks are sent one at a time, each after the last is acknowledged, so
    // the next is always one more. A repeat of the current block means an
    // acknowledgement was lost, which is the sender's business to retry and
    // not a block to append twice.
    if numbered != going.block.wrapping_add(1) {
        return Err(transfer_error::wrong_block);
    }

    let carried = &message[payload..];
    if carried.len() > block_bytes {
        return Err(transfer_error::overlong_block);
    }
    let Some(room) = file.get_mut(going.read..going.read + carried.len()) else {
        return Err(transfer_error::no_room);
    };
    room.copy_from_slice(carried);

    if !going.started {
        going.port = arrived.from_port;
        going.started = true;
    }
    going.block = numbered;
    going.read += carried.len();
    // A short block is the last one. A file whose length is a whole number of
    // blocks therefore ends with a block carrying nothing, which is not a
    // special case here: it is short.
    going.complete = carried.len() < block_bytes;
    Ok(carried.len())
}

/// Name each refusal, so a record says which one happened.
pub(super) fn transfer_named(error: transfer_error) -> &'static str {
    match error {
        transfer_error::too_short => "too_short",
        transfer_error::truncated => "truncated",
        transfer_error::not_a_block => "not_a_block",
        transfer_error::refused => "refused",
        transfer_error::wrong_block => "wrong_block",
        transfer_error::overlong_block => "overlong_block",
        transfer_error::no_room => "no_room",
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    /// A datagram as UDP would have read it, from the port a server chose.
    fn from_port(port: u16) -> received {
        received {
            from_port: port,
            to_port: 0,
            payload_at: 0,
            payload_bytes: 0,
        }
    }

    /// A block of data as a server would send it.
    fn a_block(number: u16, bytes: usize) -> std::vec::Vec<u8> {
        let mut message = std::vec![0u8; header_bytes + bytes];
        message[..2].copy_from_slice(&data.to_be_bytes());
        message[2..4].copy_from_slice(&number.to_be_bytes());
        for (index, byte) in message[header_bytes..].iter_mut().enumerate() {
            *byte = index as u8;
        }
        message
    }

    #[test]
    fn a_request_names_the_file_and_the_mode_with_terminators() {
        let mut bytes = [0xaau8; 32];
        let whole = request(&mut bytes, b"boot").unwrap();
        assert_eq!(whole, 2 + 4 + 1 + 5 + 1);
        assert_eq!(&bytes[..2], &[0, 1]);
        assert_eq!(&bytes[2..6], b"boot");
        // The terminators are what separate the fields: there is no length
        // anywhere in the request, so dropping one runs the two together.
        assert_eq!(bytes[6], 0);
        assert_eq!(&bytes[7..12], b"octet");
        assert_eq!(bytes[12], 0);

        let mut small = [0u8; 8];
        assert_eq!(request(&mut small, b"boot"), Err(transfer_error::too_short));
    }

    #[test]
    fn an_acknowledgement_names_the_block() {
        let mut bytes = [0xaau8; header_bytes];
        assert_eq!(acknowledgement(&mut bytes, 300), Ok(header_bytes));
        assert_eq!(&bytes, &[0, 4, 0x01, 0x2c]);
        let mut small = [0u8; 3];
        assert_eq!(
            acknowledgement(&mut small, 1),
            Err(transfer_error::too_short)
        );
    }

    #[test]
    fn the_port_to_answer_on_is_learned_from_the_first_block() {
        // The thing about this protocol that catches people out: the server
        // answers from a port it chose, not from the one it was asked on, and
        // expects the rest of the conversation there.
        let mut going = transfer::new();
        assert!(!going.started);
        let mut file = [0u8; 2048];
        take(&mut going, &from_port(40_001), &a_block(1, 512), &mut file).unwrap();
        assert!(going.started);
        assert_eq!(going.port, 40_001);
        assert_ne!(going.port, request_port);

        // And it is learned once: a later block does not move it, so a stray
        // datagram from somewhere else cannot redirect the transfer.
        take(&mut going, &from_port(40_002), &a_block(2, 10), &mut file).unwrap();
        assert_eq!(going.port, 40_001);
    }

    #[test]
    fn blocks_are_appended_in_order_and_a_short_one_ends_the_transfer() {
        let mut going = transfer::new();
        let mut file = [0u8; 2048];
        assert_eq!(
            take(&mut going, &from_port(1), &a_block(1, 512), &mut file),
            Ok(512)
        );
        assert!(!going.complete);
        assert_eq!(going.read, 512);
        assert_eq!(
            take(&mut going, &from_port(1), &a_block(2, 100), &mut file),
            Ok(100)
        );
        assert!(going.complete);
        assert_eq!(going.read, 612);
        // Appended rather than overwritten: the second block's bytes follow
        // the first's.
        assert_eq!(file[512], 0);
        assert_eq!(file[513], 1);
    }

    #[test]
    fn a_file_a_whole_number_of_blocks_long_ends_with_an_empty_block() {
        // Not a special case: a block carrying nothing is short, and short is
        // what ends a transfer. Without a final empty block there would be no
        // way to tell a complete 512-byte file from one still arriving.
        let mut going = transfer::new();
        let mut file = [0u8; 1024];
        take(&mut going, &from_port(1), &a_block(1, 512), &mut file).unwrap();
        assert!(!going.complete);
        assert_eq!(
            take(&mut going, &from_port(1), &a_block(2, 0), &mut file),
            Ok(0)
        );
        assert!(going.complete);
        assert_eq!(going.read, 512);
    }

    #[test]
    fn a_repeated_or_skipped_block_is_refused_rather_than_appended() {
        let mut going = transfer::new();
        let mut file = [0u8; 2048];
        take(&mut going, &from_port(1), &a_block(1, 512), &mut file).unwrap();
        // A repeat means our acknowledgement was lost. Appending it twice
        // would corrupt the file with a duplicate 512 bytes.
        assert_eq!(
            take(&mut going, &from_port(1), &a_block(1, 512), &mut file),
            Err(transfer_error::wrong_block)
        );
        // A skip means a block was lost, and appending would leave a hole
        // while the length said otherwise.
        assert_eq!(
            take(&mut going, &from_port(1), &a_block(3, 512), &mut file),
            Err(transfer_error::wrong_block)
        );
        assert_eq!(going.read, 512);
    }

    #[test]
    fn an_error_from_the_server_is_told_apart_from_silence() {
        let mut going = transfer::new();
        let mut file = [0u8; 512];
        let mut message = [0u8; 16];
        message[..2].copy_from_slice(&failure.to_be_bytes());
        assert_eq!(
            take(&mut going, &from_port(1), &message, &mut file),
            Err(transfer_error::refused)
        );
        // Anything else that is not a block is its own answer: the server is
        // speaking, but not sending a file.
        let mut request_back = [0u8; 16];
        request_back[..2].copy_from_slice(&read_request.to_be_bytes());
        assert_eq!(
            take(&mut going, &from_port(1), &request_back, &mut file),
            Err(transfer_error::not_a_block)
        );
    }

    #[test]
    fn every_refusal_is_reachable_and_named() {
        let mut going = transfer::new();

        let mut file = [0u8; 2048];
        assert_eq!(
            take(&mut going, &from_port(1), &[0, 3, 0], &mut file),
            Err(transfer_error::truncated)
        );
        // More data than a block may carry, which would otherwise be appended
        // and silently overrun whatever the caller sized its buffer for.
        assert_eq!(
            take(&mut going, &from_port(1), &a_block(1, 513), &mut file),
            Err(transfer_error::overlong_block)
        );
        // A file longer than there is room for stops rather than writing past
        // the end of it.
        let mut cramped = [0u8; 600];
        let mut small = transfer::new();
        take(&mut small, &from_port(1), &a_block(1, 512), &mut cramped).unwrap();
        assert_eq!(
            take(&mut small, &from_port(1), &a_block(2, 512), &mut cramped),
            Err(transfer_error::no_room)
        );

        let named = [
            transfer_error::too_short,
            transfer_error::truncated,
            transfer_error::not_a_block,
            transfer_error::refused,
            transfer_error::wrong_block,
            transfer_error::overlong_block,
            transfer_error::no_room,
        ];
        let mut seen = std::vec::Vec::new();
        for error in named {
            let name = transfer_named(error);
            assert!(!name.is_empty());
            assert!(!seen.contains(&name), "two refusals share the name {name}");
            seen.push(name);
        }
    }
}
