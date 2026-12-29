//! Packets held back until this kernel knows where to send them.
//!
//! [ADR 0341](../../../../docs/adr/0341-being-pinged.md) named the gap this
//! closes. A packet addressed to a host whose hardware address is unknown was
//! **built and then dropped**: `send_to` asked who holds the address and
//! returned a refusal, and by the time the answer arrived there was nothing
//! left to send. So this kernel could only ever talk to a host it had already
//! heard from, and every *first* word to a stranger was lost.
//!
//! What is held is the **payload**, not a half-built frame. The destination
//! hardware address is precisely what is missing, so a frame cannot be
//! finished; holding one with a placeholder and patching it later would mean
//! two places that know how a frame is laid out.
//!
//! # One packet per destination
//!
//! A second packet to an address already waiting **replaces** the first, and
//! says so. That is what a stack is required to do -- holding a queue per
//! destination turns one unanswered question into an unbounded hold -- but
//! replacing is still losing a packet, and a caller that cannot see it happen
//! would read the loss as the network dropping something.
//!
//! # What is not here
//!
//! **Nothing expires.** A held packet waits until its answer arrives or its
//! slot is taken, and an address that never answers holds its slot forever. A
//! timeout needs a clock, and at the point in boot where this runs the
//! monotonic clock reads zero. A full table refuses, which is at least a
//! refusal somebody can see.

/// How many destinations can be waiting at once.
pub(super) const waiting: usize = 4;
/// The most payload a held packet can carry: one frame, less its header.
pub(super) const most_body_bytes: usize = 1508;

/// Why a packet was not held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum unheld {
    /// More payload than one frame can carry.
    too_large,
    /// Every slot holds a packet for a different address.
    no_room,
}

/// What came of holding one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum held {
    /// Held in a slot that was free.
    waiting,
    /// Held in place of an earlier packet to the same address, which is gone.
    replaced,
}

/// One destination's held payload.
struct slot {
    /// Which address it is for, or `None` for a free slot. An address is not
    /// its own emptiness marker: `0.0.0.0` is a value a caller could pass.
    to: Option<[u8; 4]>,
    carrying: u16,
    bytes: usize,
    body: [u8; most_body_bytes],
}

impl slot {
    const fn new() -> Self {
        Self {
            to: None,
            carrying: 0,
            bytes: 0,
            body: [0; most_body_bytes],
        }
    }
}

/// The table itself.
pub(super) struct packets {
    slots: [slot; waiting],
}

impl packets {
    pub(super) const fn new() -> Self {
        Self {
            slots: [const { slot::new() }; waiting],
        }
    }

    /// Hold `body` for `to`, to be sent once its hardware address is known.
    pub(super) fn hold(&mut self, to: [u8; 4], carrying: u16, body: &[u8]) -> Result<held, unheld> {
        if body.len() > most_body_bytes {
            return Err(unheld::too_large);
        }
        // An address already waiting takes precedence over a free slot, so
        // that one destination can never occupy two.
        let mut free = None;
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.to == Some(to) {
                self.fill(index, to, carrying, body);
                return Ok(held::replaced);
            }
            if slot.to.is_none() && free.is_none() {
                free = Some(index);
            }
        }
        match free {
            Some(index) => {
                self.fill(index, to, carrying, body);
                Ok(held::waiting)
            }
            None => Err(unheld::no_room),
        }
    }

    fn fill(&mut self, index: usize, to: [u8; 4], carrying: u16, body: &[u8]) {
        let slot = &mut self.slots[index];
        slot.to = Some(to);
        slot.carrying = carrying;
        slot.bytes = body.len();
        slot.body[..body.len()].copy_from_slice(body);
    }

    /// Take the packet waiting for `to`, copying it into `into`.
    ///
    /// Returns what it carries and how much, and **frees the slot**: a packet
    /// is taken once. A caller that took one and then failed to send it has
    /// lost it, which is the honest outcome -- the alternative is a packet that
    /// is sent twice when a second answer arrives.
    pub(super) fn take_for(&mut self, to: [u8; 4], into: &mut [u8]) -> Option<(u16, usize)> {
        for slot in self.slots.iter_mut() {
            if slot.to != Some(to) {
                continue;
            }
            let bytes = slot.bytes;
            let room = into.get_mut(..bytes)?;
            room.copy_from_slice(&slot.body[..bytes]);
            let carrying = slot.carrying;
            slot.to = None;
            slot.bytes = 0;
            return Some((carrying, bytes));
        }
        None
    }

    /// How many destinations are waiting.
    pub(super) fn held_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.to.is_some()).count()
    }

    /// Whether anything is waiting for `to`.
    pub(super) fn waiting_for(&self, to: [u8; 4]) -> bool {
        self.slots.iter().any(|slot| slot.to == Some(to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const first: [u8; 4] = [10, 0, 2, 2];
    const second: [u8; 4] = [10, 0, 2, 3];

    #[test]
    fn a_held_packet_comes_back_whole() {
        let mut table = packets::new();
        assert_eq!(table.hold(first, 0x0800, b"a payload"), Ok(held::waiting));
        assert!(table.waiting_for(first));
        assert_eq!(table.held_count(), 1);

        let mut into = [0u8; 64];
        assert_eq!(table.take_for(first, &mut into), Some((0x0800, 9)));
        assert_eq!(&into[..9], b"a payload");
        assert_eq!(table.held_count(), 0, "and the slot is free again");
    }

    #[test]
    fn a_packet_is_taken_once() {
        // Otherwise a second answer for the same address sends it twice.
        let mut table = packets::new();
        table.hold(first, 1, b"once").expect("held");
        let mut into = [0u8; 64];
        assert!(table.take_for(first, &mut into).is_some());
        assert_eq!(table.take_for(first, &mut into), None, "already taken");
    }

    #[test]
    fn nothing_comes_back_for_an_address_that_is_not_waiting() {
        let mut table = packets::new();
        table.hold(first, 1, b"for first").expect("held");
        let mut into = [0u8; 64];
        assert_eq!(table.take_for(second, &mut into), None);
        assert!(table.waiting_for(first), "and the other is still waiting");
    }

    #[test]
    fn one_destination_never_occupies_two_slots() {
        // A second packet to a waiting address REPLACES the first and says so.
        // Were it to take a free slot instead, one unanswered question would
        // fill the table on its own.
        let mut table = packets::new();
        assert_eq!(table.hold(first, 1, b"older"), Ok(held::waiting));
        assert_eq!(table.hold(first, 2, b"newer"), Ok(held::replaced));
        assert_eq!(table.held_count(), 1);

        let mut into = [0u8; 64];
        assert_eq!(table.take_for(first, &mut into), Some((2, 5)));
        assert_eq!(&into[..5], b"newer", "the newer one is what waits");
    }

    #[test]
    fn every_slot_can_hold_a_different_destination() {
        let mut table = packets::new();
        for index in 0..waiting {
            let to = [10, 0, 2, index as u8];
            assert_eq!(
                table.hold(to, 1, b"body"),
                Ok(held::waiting),
                "slot {index}"
            );
        }
        assert_eq!(table.held_count(), waiting);
    }

    #[test]
    fn a_full_table_refuses_rather_than_evicting_a_stranger() {
        // Nothing expires, so a full table is reachable and has to refuse. The
        // alternative -- dropping somebody else's packet to make room -- turns
        // one unanswered question into another host's lost packet.
        let mut table = packets::new();
        for index in 0..waiting {
            table
                .hold([10, 0, 2, index as u8], 1, b"body")
                .expect("held");
        }
        assert_eq!(
            table.hold([10, 0, 2, 200], 1, b"late"),
            Err(unheld::no_room)
        );
        for index in 0..waiting {
            assert!(
                table.waiting_for([10, 0, 2, index as u8]),
                "slot {index} kept"
            );
        }
    }

    #[test]
    fn a_freed_slot_is_used_again() {
        let mut table = packets::new();
        for index in 0..waiting {
            table
                .hold([10, 0, 2, index as u8], 1, b"body")
                .expect("held");
        }
        let mut into = [0u8; 64];
        table.take_for([10, 0, 2, 1], &mut into).expect("taken");
        assert_eq!(table.hold([10, 0, 2, 200], 1, b"late"), Ok(held::waiting));
    }

    #[test]
    fn a_body_too_large_is_refused_rather_than_truncated() {
        let mut table = packets::new();
        let big = [0u8; most_body_bytes + 1];
        assert_eq!(table.hold(first, 1, &big), Err(unheld::too_large));
        assert_eq!(table.held_count(), 0);

        let exact = [0u8; most_body_bytes];
        assert_eq!(table.hold(first, 1, &exact), Ok(held::waiting));
    }

    #[test]
    fn a_buffer_too_small_for_the_packet_leaves_it_waiting() {
        // Refusing to copy is not refusing to hold: a caller with no room now
        // may have room later, and taking the packet out into nowhere would
        // lose it.
        let mut table = packets::new();
        table.hold(first, 1, b"a payload").expect("held");
        let mut tiny = [0u8; 4];
        assert_eq!(table.take_for(first, &mut tiny), None);
        assert!(table.waiting_for(first), "still waiting, not thrown away");

        let mut into = [0u8; 64];
        assert_eq!(table.take_for(first, &mut into), Some((1, 9)));
    }

    #[test]
    fn the_unassigned_address_is_a_destination_like_any_other() {
        // `None` marks a free slot, not a zero address -- so holding for
        // 0.0.0.0 does not read as an empty slot and lose the packet.
        let mut table = packets::new();
        assert_eq!(table.hold([0, 0, 0, 0], 1, b"zero"), Ok(held::waiting));
        assert_eq!(table.held_count(), 1);
        let mut into = [0u8; 64];
        assert_eq!(table.take_for([0, 0, 0, 0], &mut into), Some((1, 4)));
    }

    #[test]
    fn an_empty_body_is_held_and_comes_back_empty() {
        let mut table = packets::new();
        assert_eq!(table.hold(first, 9, b""), Ok(held::waiting));
        let mut into = [0u8; 64];
        assert_eq!(table.take_for(first, &mut into), Some((9, 0)));
    }
}
