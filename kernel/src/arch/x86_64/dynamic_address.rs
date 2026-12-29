//! Asking the segment for an address instead of assuming one.
//!
//! Every address this kernel has used so far was a constant chosen to match
//! what a user-mode backend happens to hand out. That works until it does not,
//! and it is not how a host joins a network. DHCP is how: broadcast a request
//! from no address at all, and a server offers one.
//!
//! The message is mostly a fossil. Its fixed part was designed for booting
//! diskless machines over a network, so it carries a client address, a server
//! address, a gateway address, a server name and a boot file name, nearly all
//! of which are zero here. What matters is the transaction identifier, which
//! ties an offer to a request, the hardware address, which says who is asking,
//! and the options after the fixed part, which is where DHCP proper lives.

/// The fixed part, before the options.
const fixed_bytes: usize = 236;
/// The four bytes that mark the options as DHCP's rather than BOOTP's.
const cookie: [u8; 4] = [99, 130, 83, 99];
/// The whole message this kernel sends: the fixed part, the cookie, and three
/// options. A request needs very little; it is the reply that is long.
pub(super) const request_bytes: usize = fixed_bytes + cookie.len() + 6;

/// The largest reply this kernel will read.
///
/// A server answers with rather more than it was asked: a subnet mask, a
/// router, name servers, a lease time. This is the smallest message every DHCP
/// implementation must accept, which makes it the size a reply is allowed to
/// be, and the options are walked rather than strided so the extras cost
/// nothing to pass over.
pub(super) const reply_bytes: usize = 576;

/// The request that claims an offer: longer than a discover, because it names
/// the address and the server as well as its own type.
pub(super) const claim_bytes: usize = fixed_bytes + cookie.len() + 16;

const operation: usize = 0;
const hardware_type: usize = 1;
const hardware_length: usize = 2;
const transaction: usize = 4;
const flags: usize = 10;
const your_address: usize = 16;
const client_hardware: usize = 28;

/// Operations: a request from a client, a reply from a server.
const from_client: u8 = 1;
const from_server: u8 = 2;
/// Ethernet, and the length of an address on it.
const ethernet: u8 = 1;
const ethernet_bytes: u8 = 6;
/// Asking the server to broadcast its reply. A host with no address yet cannot
/// be sure it will accept a packet addressed to one, so the specification has
/// this bit to ask for a broadcast instead.
const broadcast: u16 = 0x8000;

/// Option codes, of which three matter here.
const option_message_type: u8 = 53;
/// The address a client is asking to be given, and the server it is asking.
/// A request carries both: the first because the client has no address yet to
/// say it from, the second so that other servers which made offers know
/// theirs was declined.
const option_requested_address: u8 = 50;
const option_server: u8 = 54;
const option_end: u8 = 255;
const option_pad: u8 = 0;

/// Message types.
const discover: u8 = 1;
const offer: u8 = 2;
const request: u8 = 3;
const acknowledge: u8 = 5;
const refuse: u8 = 6;

/// The ports a client and a server listen on.
pub(super) const client_port: u16 = 68;
pub(super) const server_port: u16 = 67;

/// What a server offered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct offered {
    pub(super) address: [u8; 4],
    pub(super) transaction: u32,
    /// Which server offered it, from the option that names one. A request has
    /// to say which offer it is accepting, and the address in the IPv4 header
    /// is not it: a relay may have forwarded the offer.
    pub(super) server: [u8; 4],
    pub(super) server_named: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum address_error {
    too_short,
    /// Shorter than the fixed part and the cookie.
    truncated,
    /// Not a reply, or not from a server.
    not_a_reply,
    /// The options are not DHCP's.
    not_dynamic,
    /// A reply to somebody else's request.
    answers_a_different_request,
    /// A reply that is not an offer.
    not_an_offer,
    /// An offer of no address at all.
    offered_nothing,
    /// The hardware address in the reply is not this interface's.
    addressed_elsewhere,
    /// The server refused the request outright.
    refused,
    /// A reply that is neither an acknowledgement nor a refusal.
    not_an_acknowledgement,
    /// The server acknowledged an address other than the one asked for.
    acknowledged_elsewhere,
}

/// Write a discover message asking for an address.
pub(super) fn discover_request(
    into: &mut [u8],
    mac: [u8; 6],
    identity: u32,
) -> Result<usize, address_error> {
    if into.len() < request_bytes {
        return Err(address_error::too_short);
    }
    let message = &mut into[..request_bytes];
    for byte in message.iter_mut() {
        *byte = 0;
    }
    message[operation] = from_client;
    message[hardware_type] = ethernet;
    message[hardware_length] = ethernet_bytes;
    message[transaction..transaction + 4].copy_from_slice(&identity.to_be_bytes());
    // Ask for a broadcast reply: this host has no address to receive one at.
    message[flags..flags + 2].copy_from_slice(&broadcast.to_be_bytes());
    message[client_hardware..client_hardware + 6].copy_from_slice(&mac);

    let options = &mut message[fixed_bytes..];
    options[..cookie.len()].copy_from_slice(&cookie);
    // The one option a discover must carry, then a pad, then the end. The pad
    // is there because an option list of odd length is legal but awkward, and
    // a server is entitled to stop reading at the end marker either way.
    options[4] = option_message_type;
    options[5] = 1;
    options[6] = discover;
    options[7] = option_pad;
    options[8] = option_end;
    options[9] = option_pad;
    Ok(request_bytes)
}

/// Read a reply, checking it offers this interface an address.
pub(super) fn read_offer(
    message: &[u8],
    mac: [u8; 6],
    identity: u32,
) -> Result<offered, address_error> {
    if message.len() < fixed_bytes + cookie.len() {
        return Err(address_error::truncated);
    }
    if message[operation] != from_server {
        return Err(address_error::not_a_reply);
    }
    if message[fixed_bytes..fixed_bytes + cookie.len()] != cookie {
        return Err(address_error::not_dynamic);
    }
    let said = u32::from_be_bytes([
        message[transaction],
        message[transaction + 1],
        message[transaction + 2],
        message[transaction + 3],
    ]);
    // A reply to another client's request is a reply and not an answer. On a
    // segment with more than one host asking, both arrive.
    if said != identity {
        return Err(address_error::answers_a_different_request);
    }
    if message[client_hardware..client_hardware + 6] != mac {
        return Err(address_error::addressed_elsewhere);
    }

    let (kind, server) = walk_options(message)?;
    if kind != Some(offer) {
        return Err(address_error::not_an_offer);
    }

    let mut address = [0u8; 4];
    address.copy_from_slice(&message[your_address..your_address + 4]);
    if address == [0, 0, 0, 0] {
        return Err(address_error::offered_nothing);
    }
    Ok(offered {
        address,
        transaction: said,
        server: server.unwrap_or([0; 4]),
        server_named: server.is_some(),
    })
}

/// Walk the options, returning the message type and the server named, if any.
///
/// The options are a list of code-length-value, with two codes that carry
/// neither a length nor a value, so the walk cannot assume a stride. A code
/// with no length byte after it, or a length longer than what remains, is a
/// truncated list rather than an option; reading either would read whatever
/// followed the message in the buffer.
fn walk_options(message: &[u8]) -> Result<(Option<u8>, Option<[u8; 4]>), address_error> {
    let mut at = fixed_bytes + cookie.len();
    let mut kind = None;
    let mut server = None;
    while at < message.len() {
        let code = message[at];
        if code == option_end {
            break;
        }
        if code == option_pad {
            at += 1;
            continue;
        }
        let Some(&length) = message.get(at + 1) else {
            return Err(address_error::truncated);
        };
        let value_at = at + 2;
        let Some(value) = message.get(value_at..value_at + length as usize) else {
            return Err(address_error::truncated);
        };
        match code {
            option_message_type => kind = value.first().copied(),
            option_server if value.len() == 4 => {
                let mut named = [0u8; 4];
                named.copy_from_slice(value);
                server = Some(named);
            }
            _ => {}
        }
        at = value_at + length as usize;
    }
    Ok((kind, server))
}

/// Write a request claiming the address a server offered.
///
/// This is the half of the exchange that makes the offer real. Until a client
/// asks for what it was offered and is acknowledged, the address is only
/// reserved, and a server is free to give it to somebody else. The request is
/// still broadcast, and still from no address: the claim is not settled until
/// the acknowledgement arrives, so the client may not use the address to send
/// the very message that claims it.
pub(super) fn claim_request(
    into: &mut [u8],
    mac: [u8; 6],
    identity: u32,
    address: [u8; 4],
    server: [u8; 4],
) -> Result<usize, address_error> {
    if into.len() < claim_bytes {
        return Err(address_error::too_short);
    }
    let message = &mut into[..claim_bytes];
    for byte in message.iter_mut() {
        *byte = 0;
    }
    message[operation] = from_client;
    message[hardware_type] = ethernet;
    message[hardware_length] = ethernet_bytes;
    message[transaction..transaction + 4].copy_from_slice(&identity.to_be_bytes());
    message[flags..flags + 2].copy_from_slice(&broadcast.to_be_bytes());
    message[client_hardware..client_hardware + 6].copy_from_slice(&mac);

    let options = &mut message[fixed_bytes..];
    options[..cookie.len()].copy_from_slice(&cookie);
    let mut at = cookie.len();
    options[at] = option_message_type;
    options[at + 1] = 1;
    options[at + 2] = request;
    at += 3;
    // The address being claimed. It goes in an option and not in the client
    // address field, which stays zero until the claim is acknowledged.
    options[at] = option_requested_address;
    options[at + 1] = 4;
    options[at + 2..at + 6].copy_from_slice(&address);
    at += 6;
    // Which server's offer is being accepted, so that any other server which
    // offered knows its own was declined.
    options[at] = option_server;
    options[at + 1] = 4;
    options[at + 2..at + 6].copy_from_slice(&server);
    at += 6;
    options[at] = option_end;
    Ok(claim_bytes)
}

/// Read an acknowledgement, checking it grants the address that was claimed.
pub(super) fn read_acknowledgement(
    message: &[u8],
    mac: [u8; 6],
    identity: u32,
    claimed: [u8; 4],
) -> Result<offered, address_error> {
    if message.len() < fixed_bytes + cookie.len() {
        return Err(address_error::truncated);
    }
    if message[operation] != from_server {
        return Err(address_error::not_a_reply);
    }
    if message[fixed_bytes..fixed_bytes + cookie.len()] != cookie {
        return Err(address_error::not_dynamic);
    }
    let said = u32::from_be_bytes([
        message[transaction],
        message[transaction + 1],
        message[transaction + 2],
        message[transaction + 3],
    ]);
    if said != identity {
        return Err(address_error::answers_a_different_request);
    }
    if message[client_hardware..client_hardware + 6] != mac {
        return Err(address_error::addressed_elsewhere);
    }

    let (kind, server) = walk_options(message)?;
    // A refusal is a real answer and a different one from silence, so it is
    // named rather than lumped in with everything that is not an
    // acknowledgement.
    if kind == Some(refuse) {
        return Err(address_error::refused);
    }
    if kind != Some(acknowledge) {
        return Err(address_error::not_an_acknowledgement);
    }

    let mut address = [0u8; 4];
    address.copy_from_slice(&message[your_address..your_address + 4]);
    if address == [0, 0, 0, 0] {
        return Err(address_error::offered_nothing);
    }
    // A server may acknowledge a different address than was asked for, and a
    // client that assumed otherwise would configure one it was not granted.
    if address != claimed {
        return Err(address_error::acknowledged_elsewhere);
    }
    Ok(offered {
        address,
        transaction: said,
        server: server.unwrap_or([0; 4]),
        server_named: server.is_some(),
    })
}

pub(super) const fn address_named(error: address_error) -> &'static str {
    match error {
        address_error::too_short => "too_short",
        address_error::truncated => "truncated",
        address_error::not_a_reply => "not_a_reply",
        address_error::not_dynamic => "not_dynamic",
        address_error::answers_a_different_request => "answers_a_different_request",
        address_error::not_an_offer => "not_an_offer",
        address_error::offered_nothing => "offered_nothing",
        address_error::addressed_elsewhere => "addressed_elsewhere",
        address_error::refused => "refused",
        address_error::not_an_acknowledgement => "not_an_acknowledgement",
        address_error::acknowledged_elsewhere => "acknowledged_elsewhere",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const mac: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const identity: u32 = 0x4558_0001;

    fn a_request() -> [u8; request_bytes] {
        let mut bytes = [0xaau8; request_bytes];
        assert_eq!(
            discover_request(&mut bytes, mac, identity),
            Ok(request_bytes)
        );
        bytes
    }

    /// The offer a correct server would send back, in a buffer the size a
    /// real one arrives in rather than the size this kernel's request is.
    fn an_offer(address: [u8; 4]) -> [u8; reply_bytes] {
        let mut bytes = [0u8; reply_bytes];
        bytes[..request_bytes].copy_from_slice(&a_request());
        bytes[operation] = from_server;
        bytes[your_address..your_address + 4].copy_from_slice(&address);
        bytes[fixed_bytes + 6] = offer;
        // Past the request's own end marker, a real reply carries more
        // options; the end is restated where this one stops.
        bytes[fixed_bytes + 8] = option_end;
        bytes
    }

    #[test]
    fn a_discover_says_who_is_asking_and_what_it_is_asking_for() {
        let bytes = a_request();
        assert_eq!(bytes[operation], from_client);
        assert_eq!(bytes[hardware_type], ethernet);
        assert_eq!(bytes[hardware_length], 6);
        assert_eq!(
            &bytes[transaction..transaction + 4],
            &identity.to_be_bytes()
        );
        // The broadcast bit, because this host has no address to be replied to.
        assert_eq!(&bytes[flags..flags + 2], &[0x80, 0x00]);
        assert_eq!(&bytes[client_hardware..client_hardware + 6], &mac);
        // The cookie that makes the options DHCP's rather than BOOTP's.
        assert_eq!(&bytes[fixed_bytes..fixed_bytes + 4], &cookie);
        assert_eq!(&bytes[fixed_bytes + 4..fixed_bytes + 7], &[53, 1, 1]);
        // The client address stays zero: asking from nowhere is the point.
        assert_eq!(&bytes[12..16], &[0, 0, 0, 0]);
    }

    #[test]
    fn an_offer_is_read_back_as_the_address_it_offers() {
        assert_eq!(
            read_offer(&an_offer([10, 0, 2, 15]), mac, identity),
            Ok(offered {
                address: [10, 0, 2, 15],
                transaction: identity,
                server: [0; 4],
                server_named: false,
            })
        );
    }

    #[test]
    fn a_reply_to_another_host_is_not_an_answer() {
        // Another client's transaction, and another client's hardware address.
        // Both arrive on a shared segment and neither is ours.
        let good = an_offer([10, 0, 2, 15]);
        assert_eq!(
            read_offer(&good, mac, 0x1234_5678),
            Err(address_error::answers_a_different_request)
        );
        let mut elsewhere = good;
        elsewhere[client_hardware] ^= 0xff;
        assert_eq!(
            read_offer(&elsewhere, mac, identity),
            Err(address_error::addressed_elsewhere)
        );
    }

    #[test]
    fn the_options_are_walked_rather_than_strided() {
        // Pads before and after the message type, which a walk handles and a
        // fixed stride does not. A server is free to send these.
        let mut padded = an_offer([10, 0, 2, 15]);
        let options = &mut padded[fixed_bytes + 4..];
        options[0] = option_pad;
        options[1] = option_pad;
        options[2] = option_message_type;
        options[3] = 1;
        options[4] = offer;
        options[5] = option_end;
        assert_eq!(
            read_offer(&padded, mac, identity).map(|read| read.address),
            Ok([10, 0, 2, 15])
        );

        // An option before the message type, whose length must be stepped over
        // rather than read as a code.
        let mut ordered = an_offer([10, 0, 2, 15]);
        let options = &mut ordered[fixed_bytes + 4..];
        options[0] = 1;
        options[1] = 4;
        options[2..6].copy_from_slice(&[255, 255, 255, 0]);
        options[6] = option_message_type;
        options[7] = 1;
        options[8] = offer;
        options[9] = option_end;
        assert_eq!(
            read_offer(&ordered, mac, identity).map(|read| read.address),
            Ok([10, 0, 2, 15])
        );
    }

    #[test]
    fn a_truncated_option_list_is_refused_rather_than_read_past() {
        // A code with no length after it, and a length longer than what
        // remains. Both would otherwise read whatever followed the message.
        let mut cut = an_offer([10, 0, 2, 15]);
        let end = cut.len();
        cut[fixed_bytes + 4] = option_message_type;
        for byte in cut[fixed_bytes + 5..end].iter_mut() {
            *byte = option_pad;
        }
        // Now the list is: type, then pads to the end, with no end marker. The
        // length byte reads as a pad's zero, so the value is empty and the
        // type is never found.
        assert_eq!(
            read_offer(&cut, mac, identity),
            Err(address_error::not_an_offer)
        );

        // A length longer than what remains of the message. The message is
        // cut to just past the option's own header, so the value it claims
        // runs off the end; reading it would read whatever a device left in
        // the buffer after the datagram.
        let mut lying = an_offer([10, 0, 2, 15]);
        lying[fixed_bytes + 4] = 1;
        lying[fixed_bytes + 5] = 200;
        assert_eq!(
            read_offer(&lying[..fixed_bytes + 10], mac, identity),
            Err(address_error::truncated)
        );
        // And a code at the very last byte, with no length after it at all.
        let mut cut_short = an_offer([10, 0, 2, 15]);
        cut_short[fixed_bytes + 4] = 1;
        assert_eq!(
            read_offer(&cut_short[..fixed_bytes + 5], mac, identity),
            Err(address_error::truncated)
        );
    }

    /// What a server would send to grant a claim.
    fn an_acknowledgement(address: [u8; 4]) -> [u8; reply_bytes] {
        let mut bytes = [0u8; reply_bytes];
        bytes[..claim_bytes].copy_from_slice(&{
            let mut claim = [0u8; claim_bytes];
            claim_request(&mut claim, mac, identity, address, [10, 0, 2, 2]).unwrap();
            claim
        });
        bytes[operation] = from_server;
        bytes[your_address..your_address + 4].copy_from_slice(&address);
        bytes[fixed_bytes + cookie.len() + 2] = acknowledge;
        bytes
    }

    #[test]
    fn an_offer_names_the_server_that_made_it() {
        // The server identifier option, which a request has to echo back so
        // that any other server which offered knows it was declined. The
        // address in the IPv4 header is not it: a relay may have forwarded
        // the offer on the server's behalf.
        let mut named = an_offer([10, 0, 2, 15]);
        let options = &mut named[fixed_bytes + cookie.len()..];
        options[0] = option_message_type;
        options[1] = 1;
        options[2] = offer;
        options[3] = option_server;
        options[4] = 4;
        options[5..9].copy_from_slice(&[10, 0, 2, 2]);
        options[9] = option_end;
        assert_eq!(
            read_offer(&named, mac, identity),
            Ok(offered {
                address: [10, 0, 2, 15],
                transaction: identity,
                server: [10, 0, 2, 2],
                server_named: true,
            })
        );
        // An offer that names none is still an offer; the caller has to cope
        // with not knowing, rather than this refusing a legal message.
        let read = read_offer(&an_offer([10, 0, 2, 15]), mac, identity).unwrap();
        assert!(!read.server_named);
    }

    #[test]
    fn a_claim_names_the_address_and_the_server_it_asks() {
        let mut bytes = [0xaau8; claim_bytes];
        assert_eq!(
            claim_request(&mut bytes, mac, identity, [10, 0, 2, 15], [10, 0, 2, 2]),
            Ok(claim_bytes)
        );
        assert_eq!(bytes[operation], from_client);
        let options = &bytes[fixed_bytes + cookie.len()..];
        assert_eq!(&options[..3], &[option_message_type, 1, request]);
        assert_eq!(&options[3..9], &[option_requested_address, 4, 10, 0, 2, 15]);
        assert_eq!(&options[9..15], &[option_server, 4, 10, 0, 2, 2]);
        assert_eq!(options[15], option_end);
        // The client address field stays zero: the claim is not settled until
        // it is acknowledged, so the address may not be used to send the very
        // message that claims it.
        assert_eq!(&bytes[12..16], &[0, 0, 0, 0]);
        // And the reply is still asked for as a broadcast, for the same
        // reason: there is no address yet to receive it at.
        assert_eq!(&bytes[flags..flags + 2], &[0x80, 0x00]);
    }

    #[test]
    fn an_acknowledgement_grants_the_address_that_was_claimed() {
        let granted = an_acknowledgement([10, 0, 2, 15]);
        assert_eq!(
            read_acknowledgement(&granted, mac, identity, [10, 0, 2, 15]).map(|read| read.address),
            Ok([10, 0, 2, 15])
        );
    }

    #[test]
    fn a_server_granting_a_different_address_than_was_claimed_is_refused() {
        // A server may do this, and a client that assumed otherwise would
        // configure an address it was never granted -- which looks like
        // success and is a duplicate address on the segment.
        let elsewhere = an_acknowledgement([10, 0, 2, 99]);
        assert_eq!(
            read_acknowledgement(&elsewhere, mac, identity, [10, 0, 2, 15]),
            Err(address_error::acknowledged_elsewhere)
        );
    }

    #[test]
    fn a_refusal_is_told_apart_from_anything_else_that_is_not_a_grant() {
        // A refusal is a real answer, and a different one from silence or
        // from a message of some other type: the address is gone and asking
        // again for it will not help.
        let mut refused_claim = an_acknowledgement([10, 0, 2, 15]);
        refused_claim[fixed_bytes + cookie.len() + 2] = refuse;
        assert_eq!(
            read_acknowledgement(&refused_claim, mac, identity, [10, 0, 2, 15]),
            Err(address_error::refused)
        );

        let mut still_offering = an_acknowledgement([10, 0, 2, 15]);
        still_offering[fixed_bytes + cookie.len() + 2] = offer;
        assert_eq!(
            read_acknowledgement(&still_offering, mac, identity, [10, 0, 2, 15]),
            Err(address_error::not_an_acknowledgement)
        );

        // And an acknowledgement to somebody else's transaction is not ours.
        assert_eq!(
            read_acknowledgement(
                &an_acknowledgement([10, 0, 2, 15]),
                mac,
                0x1111,
                [10, 0, 2, 15]
            ),
            Err(address_error::answers_a_different_request)
        );
        let mut small = [0u8; 100];
        assert_eq!(
            claim_request(&mut small, mac, identity, [10, 0, 2, 15], [10, 0, 2, 2]),
            Err(address_error::too_short)
        );
    }

    #[test]
    fn every_other_refusal_is_reachable_and_named() {
        let good = an_offer([10, 0, 2, 15]);

        let mut sent_by_a_client = good;
        sent_by_a_client[operation] = from_client;
        assert_eq!(
            read_offer(&sent_by_a_client, mac, identity),
            Err(address_error::not_a_reply)
        );

        let mut plain = good;
        plain[fixed_bytes] ^= 0xff;
        assert_eq!(
            read_offer(&plain, mac, identity),
            Err(address_error::not_dynamic)
        );

        let mut acknowledged = good;
        acknowledged[fixed_bytes + 6] = 5;
        assert_eq!(
            read_offer(&acknowledged, mac, identity),
            Err(address_error::not_an_offer)
        );

        assert_eq!(
            read_offer(&an_offer([0, 0, 0, 0]), mac, identity),
            Err(address_error::offered_nothing)
        );
        assert_eq!(
            read_offer(&good[..200], mac, identity),
            Err(address_error::truncated)
        );

        let mut small = [0u8; 100];
        assert_eq!(
            discover_request(&mut small, mac, identity),
            Err(address_error::too_short)
        );

        let named = [
            address_error::refused,
            address_error::not_an_acknowledgement,
            address_error::acknowledged_elsewhere,
            address_error::too_short,
            address_error::truncated,
            address_error::not_a_reply,
            address_error::not_dynamic,
            address_error::answers_a_different_request,
            address_error::not_an_offer,
            address_error::offered_nothing,
            address_error::addressed_elsewhere,
        ];
        for (index, error) in named.iter().enumerate() {
            assert!(!address_named(*error).is_empty());
            for other in &named[index + 1..] {
                assert_ne!(address_named(*error), address_named(*other));
            }
        }
    }
}
