//! One place where an arriving packet is accepted or refused.
//!
//! # What was not here
//!
//! Every consumer decided for itself. `answer_echo` checked that the packet
//! was addressed to this host; the resolution handler checked nothing of the
//! sort because ARP has no such field; nothing looked at a UDP datagram at
//! all. There was no single answer to "is this packet for us, and do we want
//! it", and no count of what was turned away -- so a packet this host ignored
//! and a packet it never received looked exactly alike.
//!
//! # Why this is the seat of a firewall and not yet a firewall
//!
//! A firewall is a **policy**: rules someone sets, in an order, with a default.
//! This is the thing a policy needs before it can exist -- the one point every
//! arrival passes, with a verdict and a reason that is counted. The verdict
//! here is fixed, and it encodes only what this kernel can actually do
//! something with. Rules come next, and when they do they replace the body of
//! [`judge`] and nothing else.
//!
//! Calling this a firewall now would be the mistake this file is written to
//! avoid: **a gate that always says yes is not a filter, however well placed**.
//!
//! # The default
//!
//! Refuse. A packet is accepted because something here handles it, not
//! because nothing here objected. The difference matters the first time a
//! protocol is added and its arrivals are quietly accepted before anything
//! reads them.

use core::sync::atomic::{AtomicU32, Ordering};

use super::internet_header;

/// Protocol numbers this gate knows by name.
const control_messages: u8 = 1;
const udp: u8 = 17;

/// The address that means "every host on this segment".
///
/// A destination check that knows nothing of this refuses a **legitimately**
/// broadcast reply. The address server sends one: a client that has just been
/// granted an address may not yet be reachable at it, so the reply goes to
/// everybody, and a gate that compares only against this host's own address
/// throws away the very message that makes the address real.
///
/// Measured, not reasoned: the first run of this gate turned exactly one
/// packet away as addressed elsewhere, and it was the acknowledgement to a
/// renewal.
const everyone: [u8; 4] = [255, 255, 255, 255];

/// What this host will take a datagram on.
///
/// The DHCP client port, and nothing else. This host has no socket surface, so
/// there is no other port anything here could deliver to -- and saying so in
/// one line is better than letting every port through to consumers that will
/// drop them further in.
const ports_we_answer: [u16; 1] = [super::dynamic_address::client_port];

/// Why a packet was turned away.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::arch) enum refused {
    /// Not readable as an internet packet at all.
    not_a_packet,
    /// Addressed to another host. The check `answer_echo` made for itself,
    /// made once for everything.
    addressed_elsewhere,
    /// A protocol nothing here handles.
    protocol_unhandled,
    /// A port nothing here listens on.
    port_unhandled,
    /// Shorter than the header it claims.
    truncated,
}

/// What a packet is allowed to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::arch) enum allowed {
    /// A control message, for the echo answerer.
    control_message,
    /// A datagram on a port this host answers.
    datagram { from_port: u16, to_port: u16 },
}

#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::arch) const fn refused_named(why: refused) -> &'static str {
    match why {
        refused::not_a_packet => "not_a_packet",
        refused::addressed_elsewhere => "addressed_elsewhere",
        refused::protocol_unhandled => "protocol_unhandled",
        refused::port_unhandled => "port_unhandled",
        refused::truncated => "truncated",
    }
}

static accepted_count: AtomicU32 = AtomicU32::new(0);
static refused_count: AtomicU32 = AtomicU32::new(0);
static refused_elsewhere: AtomicU32 = AtomicU32::new(0);
static refused_protocol: AtomicU32 = AtomicU32::new(0);
static refused_port: AtomicU32 = AtomicU32::new(0);

/// Decide what an arriving packet is, if it is anything.
///
/// `ours` is the address this host holds. An unassigned address refuses
/// everything: a host with no address of its own cannot be the one a packet is
/// addressed to, and accepting on the strength of having nothing to compare
/// against is how a filter becomes decoration.
pub(in crate::arch) fn judge(packet: &[u8], ours: [u8; 4]) -> Result<allowed, refused> {
    let verdict = decide(packet, ours);
    match verdict {
        Ok(_) => {
            accepted_count.fetch_add(1, Ordering::Relaxed);
        }
        Err(why) => {
            refused_count.fetch_add(1, Ordering::Relaxed);
            match why {
                refused::addressed_elsewhere => {
                    refused_elsewhere.fetch_add(1, Ordering::Relaxed);
                }
                refused::protocol_unhandled => {
                    refused_protocol.fetch_add(1, Ordering::Relaxed);
                }
                refused::port_unhandled => {
                    refused_port.fetch_add(1, Ordering::Relaxed);
                }
                _ => {}
            }
        }
    }
    verdict
}

/// The decision itself, with no counting, so a test can call it freely.
fn decide(packet: &[u8], ours: [u8; 4]) -> Result<allowed, refused> {
    if ours == [0, 0, 0, 0] {
        return Err(refused::addressed_elsewhere);
    }
    let head = internet_header::read(packet).map_err(|_| refused::not_a_packet)?;
    if head.to != ours && head.to != everyone {
        return Err(refused::addressed_elsewhere);
    }
    match head.protocol {
        control_messages => Ok(allowed::control_message),
        udp => {
            let datagram = packet
                .get(head.payload_at..head.payload_at + head.payload_bytes)
                .ok_or(refused::truncated)?;
            // The ports, read here rather than left to the consumer, because
            // "which port" is the question a policy will want to answer and
            // this is the one place that sees it.
            if datagram.len() < 4 {
                return Err(refused::truncated);
            }
            let from_port = u16::from_be_bytes([datagram[0], datagram[1]]);
            let to_port = u16::from_be_bytes([datagram[2], datagram[3]]);
            if !ports_we_answer.contains(&to_port) {
                return Err(refused::port_unhandled);
            }
            Ok(allowed::datagram { from_port, to_port })
        }
        _ => Err(refused::protocol_unhandled),
    }
}

/// How many packets this gate let through, and how many it turned away.
///
/// Read only by the idle probe's report. The counting itself happens in every
/// build that has a gate to count.
#[cfg(feature = "network_idle_probe")]
pub(in crate::arch) fn accepted() -> u32 {
    accepted_count.load(Ordering::Relaxed)
}

#[cfg(feature = "network_idle_probe")]
pub(in crate::arch) fn turned_away() -> u32 {
    refused_count.load(Ordering::Relaxed)
}

#[cfg(feature = "network_idle_probe")]
pub(in crate::arch) fn turned_away_as_elsewhere() -> u32 {
    refused_elsewhere.load(Ordering::Relaxed)
}

#[cfg(feature = "network_idle_probe")]
pub(in crate::arch) fn turned_away_by_protocol() -> u32 {
    refused_protocol.load(Ordering::Relaxed)
}

#[cfg(feature = "network_idle_probe")]
pub(in crate::arch) fn turned_away_by_port() -> u32 {
    refused_port.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ours: [u8; 4] = [10, 0, 2, 15];
    const theirs: [u8; 4] = [10, 0, 2, 3];

    /// A packet from `theirs` to `to`, carrying `protocol` and `payload`.
    fn packet(into: &mut [u8], to: [u8; 4], protocol: u8, payload: &[u8]) -> usize {
        let header_bytes =
            internet_header::write(into, theirs, to, protocol, payload.len(), 0x4e49)
                .expect("a header");
        into[header_bytes..header_bytes + payload.len()].copy_from_slice(payload);
        header_bytes + payload.len()
    }

    /// A UDP datagram's first four bytes: the two ports.
    fn ports(from: u16, to: u16) -> [u8; 8] {
        let mut datagram = [0u8; 8];
        datagram[..2].copy_from_slice(&from.to_be_bytes());
        datagram[2..4].copy_from_slice(&to.to_be_bytes());
        datagram
    }

    #[test]
    fn a_control_message_for_us_is_allowed() {
        let mut buffer = [0u8; 64];
        let bytes = packet(&mut buffer, ours, control_messages, &[8, 0, 0, 0]);
        assert_eq!(decide(&buffer[..bytes], ours), Ok(allowed::control_message));
    }

    #[test]
    fn a_packet_addressed_elsewhere_is_refused() {
        // The check `answer_echo` made for itself, made once for everything --
        // and the one ARP's handler could never make.
        let mut buffer = [0u8; 64];
        let bytes = packet(&mut buffer, [10, 0, 2, 99], control_messages, &[8, 0, 0, 0]);
        assert_eq!(
            decide(&buffer[..bytes], ours),
            Err(refused::addressed_elsewhere)
        );
    }

    #[test]
    fn a_host_with_no_address_refuses_everything() {
        // Accepting on the strength of having nothing to compare against is
        // how a filter becomes decoration.
        let mut buffer = [0u8; 64];
        let bytes = packet(&mut buffer, ours, control_messages, &[8, 0, 0, 0]);
        assert_eq!(
            decide(&buffer[..bytes], [0, 0, 0, 0]),
            Err(refused::addressed_elsewhere)
        );
    }

    #[test]
    fn a_datagram_on_a_port_we_answer_is_allowed() {
        let mut buffer = [0u8; 64];
        let listening = ports_we_answer[0];
        let bytes = packet(&mut buffer, ours, udp, &ports(1234, listening));
        assert_eq!(
            decide(&buffer[..bytes], ours),
            Ok(allowed::datagram {
                from_port: 1234,
                to_port: listening,
            })
        );
    }

    #[test]
    fn a_datagram_on_any_other_port_is_refused() {
        // This host has no socket surface, so there is no other port anything
        // could deliver to. Saying so here beats letting it through to a
        // consumer that drops it further in.
        let mut buffer = [0u8; 64];
        let bytes = packet(&mut buffer, ours, udp, &ports(1234, 9999));
        assert_eq!(decide(&buffer[..bytes], ours), Err(refused::port_unhandled));
    }

    #[test]
    fn a_protocol_nothing_handles_is_refused() {
        // The DEFAULT, and the point of the default: a packet is accepted
        // because something handles it, not because nothing objected.
        let mut buffer = [0u8; 64];
        let bytes = packet(&mut buffer, ours, 6, &[0; 8]); // 6 is TCP
        assert_eq!(
            decide(&buffer[..bytes], ours),
            Err(refused::protocol_unhandled)
        );
    }

    #[test]
    fn something_that_is_not_a_packet_is_refused() {
        assert_eq!(decide(&[0u8; 3], ours), Err(refused::not_a_packet));
        assert_eq!(decide(&[], ours), Err(refused::not_a_packet));
    }

    #[test]
    fn a_datagram_too_short_for_its_ports_is_refused() {
        let mut buffer = [0u8; 64];
        let bytes = packet(&mut buffer, ours, udp, &[0, 1]);
        assert_eq!(decide(&buffer[..bytes], ours), Err(refused::truncated));
    }

    #[test]
    fn every_refusal_is_named() {
        for why in [
            refused::not_a_packet,
            refused::addressed_elsewhere,
            refused::protocol_unhandled,
            refused::port_unhandled,
            refused::truncated,
        ] {
            assert!(!refused_named(why).is_empty());
        }
    }

    #[test]
    fn the_gate_is_not_yet_a_filter_anyone_configures() {
        // Pinned so that calling this a firewall becomes a decision. The
        // verdict is fixed: there is no rule, no order and no default anyone
        // sets. A gate that always said yes would not be a filter however well
        // placed, and this one at least says no -- but to a fixed list.
        assert_eq!(ports_we_answer.len(), 1, "one port, not a policy");
    }

    #[test]
    fn a_broadcast_datagram_on_a_port_we_answer_is_allowed() {
        // The address server broadcasts: a client just granted an address may
        // not be reachable at it yet. A gate that compares only against this
        // host's own address throws away the message that makes the address
        // real -- measured, not reasoned. The first run of this gate turned
        // exactly one packet away as addressed elsewhere and it was the
        // acknowledgement to a renewal.
        let mut buffer = [0u8; 64];
        let listening = ports_we_answer[0];
        let bytes = packet(&mut buffer, everyone, udp, &ports(67, listening));
        assert_eq!(
            decide(&buffer[..bytes], ours),
            Ok(allowed::datagram {
                from_port: 67,
                to_port: listening,
            })
        );
    }

    #[test]
    fn a_broadcast_on_a_port_we_do_not_answer_is_still_refused() {
        // Broadcast is not a way past the gate: it widens WHO a packet may be
        // addressed to and nothing else.
        let mut buffer = [0u8; 64];
        let bytes = packet(&mut buffer, everyone, udp, &ports(1234, 9999));
        assert_eq!(decide(&buffer[..bytes], ours), Err(refused::port_unhandled));
    }

    #[test]
    fn a_broadcast_carrying_a_protocol_nothing_handles_is_still_refused() {
        let mut buffer = [0u8; 64];
        let bytes = packet(&mut buffer, everyone, 6, &[0; 8]);
        assert_eq!(
            decide(&buffer[..bytes], ours),
            Err(refused::protocol_unhandled)
        );
    }

    #[test]
    fn a_host_with_no_address_refuses_a_broadcast_too() {
        // This one is a judgement call worth pinning: a host with no address
        // cannot vouch for anything, and the exchange that GETS it an address
        // runs through its own probe rather than this gate.
        let mut buffer = [0u8; 64];
        let bytes = packet(&mut buffer, everyone, udp, &ports(67, ports_we_answer[0]));
        assert_eq!(
            decide(&buffer[..bytes], [0, 0, 0, 0]),
            Err(refused::addressed_elsewhere)
        );
    }
}
