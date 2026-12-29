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
/// How long a packet waits for an address before it is given up on, in timer
/// ticks.
///
/// A tick is about ten milliseconds, so this is about a second -- long enough
/// for an answer from anything on the same segment, and short enough that one
/// silent host does not hold a slot through a whole boot. In ticks and not in
/// seconds because a tick is what this kernel can count.
pub(super) const waits_for: u64 = 100;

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
    /// Held in a slot freed by giving up on packets that had waited past
    /// answering. Reported separately because somebody else's packet was
    /// dropped to make room for this one, even if it was already lost.
    waiting_after_expiry(usize),
}

/// One destination's held payload.
struct slot {
    /// Which address it is for, or `None` for a free slot. An address is not
    /// its own emptiness marker: `0.0.0.0` is a value a caller could pass.
    to: Option<[u8; 4]>,
    carrying: u16,
    bytes: usize,
    /// The tick this was held at, or `None` if there was no clock to read
    /// when it was held.
    ///
    /// `None` is not zero. A slot held before the timer was delivering has an
    /// **unknown** age, and guessing zero would make it look ancient the
    /// moment a real clock started -- so such a slot never expires by age. It
    /// can still be taken or replaced, so it is not immortal; it is only never
    /// given up on for a reason nobody can measure.
    ///
    /// Held, not computed: a slot cannot age itself, and nothing here reads a
    /// clock. Every caller passes the time in, so this table can be tested
    /// against a clock that does exactly what a test says.
    since: Option<u64>,
    body: [u8; most_body_bytes],
}

impl slot {
    const fn new() -> Self {
        Self {
            to: None,
            carrying: 0,
            bytes: 0,
            since: None,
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
    pub(super) fn hold(
        &mut self,
        to: [u8; 4],
        carrying: u16,
        body: &[u8],
        now: Option<u64>,
    ) -> Result<held, unheld> {
        if body.len() > most_body_bytes {
            return Err(unheld::too_large);
        }
        // An address already waiting takes precedence over a free slot, so
        // that one destination can never occupy two.
        let mut free = None;
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.to == Some(to) {
                self.fill(index, to, carrying, body, now);
                return Ok(held::replaced);
            }
            if slot.to.is_none() && free.is_none() {
                free = Some(index);
            }
        }
        if let Some(index) = free {
            self.fill(index, to, carrying, body, now);
            return Ok(held::waiting);
        }

        // Full. Rather than refuse outright, drop whatever has waited past
        // answering and try once more. **This is the only sweep there is**:
        // nothing runs in the background, so a slot is reclaimed when the
        // pressure for it appears and not a moment before. A table that is
        // never full is never swept, and that is the right trade while there
        // is nothing to run a sweep from.
        // A full table with no clock to read cannot tell what has waited too
        // long, so it refuses rather than guessing which packet to drop.
        let freed = match now {
            Some(now) => self.expire(now, waits_for),
            None => 0,
        };
        if freed == 0 {
            return Err(unheld::no_room);
        }
        match self.slots.iter().position(|slot| slot.to.is_none()) {
            Some(index) => {
                self.fill(index, to, carrying, body, now);
                Ok(held::waiting_after_expiry(freed))
            }
            // Unreachable while `expire` frees what it counts, and written as a
            // refusal rather than an unwrap because the alternative is a panic
            // reachable from a clock reading oddly.
            None => Err(unheld::no_room),
        }
    }

    /// Free every slot held longer than `waits` ticks, and say how many.
    ///
    /// Age is `now` minus the tick it was held at, saturating: a `now` earlier
    /// than a slot's own tick reads as no age at all rather than an enormous
    /// one, so a clock that went backwards empties nothing.
    pub(super) fn expire(&mut self, now: u64, waits: u64) -> usize {
        let mut freed = 0;
        for slot in self.slots.iter_mut() {
            if slot.to.is_none() {
                continue;
            }
            // A slot whose age nobody can measure is not given up on for it.
            let Some(since) = slot.since else {
                continue;
            };
            if now.saturating_sub(since) > waits {
                slot.to = None;
                slot.bytes = 0;
                freed += 1;
            }
        }
        freed
    }

    /// How long the oldest thing waiting has waited, or `None` if nothing is.
    pub(super) fn longest_wait(&self, now: u64) -> Option<u64> {
        self.slots
            .iter()
            .filter(|slot| slot.to.is_some())
            .filter_map(|slot| slot.since)
            .map(|since| now.saturating_sub(since))
            .max()
    }

    fn fill(&mut self, index: usize, to: [u8; 4], carrying: u16, body: &[u8], now: Option<u64>) {
        let slot = &mut self.slots[index];
        slot.to = Some(to);
        slot.carrying = carrying;
        slot.bytes = body.len();
        slot.since = now;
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

    /// How many slots hold something whose age nobody can measure.
    ///
    /// Reported rather than hidden: these are the packets expiry cannot reach,
    /// and a number above zero says the clock was unreadable when they were
    /// held.
    pub(super) fn held_at_an_unknown_time(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.to.is_some() && slot.since.is_none())
            .count()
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
        assert_eq!(
            table.hold(first, 0x0800, b"a payload", Some(0)),
            Ok(held::waiting)
        );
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
        table.hold(first, 1, b"once", Some(0)).expect("held");
        let mut into = [0u8; 64];
        assert!(table.take_for(first, &mut into).is_some());
        assert_eq!(table.take_for(first, &mut into), None, "already taken");
    }

    #[test]
    fn nothing_comes_back_for_an_address_that_is_not_waiting() {
        let mut table = packets::new();
        table.hold(first, 1, b"for first", Some(0)).expect("held");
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
        assert_eq!(table.hold(first, 1, b"older", Some(0)), Ok(held::waiting));
        assert_eq!(table.hold(first, 2, b"newer", Some(0)), Ok(held::replaced));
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
                table.hold(to, 1, b"body", Some(0)),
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
                .hold([10, 0, 2, index as u8], 1, b"body", Some(0))
                .expect("held");
        }
        assert_eq!(
            table.hold([10, 0, 2, 200], 1, b"late", Some(0)),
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
                .hold([10, 0, 2, index as u8], 1, b"body", Some(0))
                .expect("held");
        }
        let mut into = [0u8; 64];
        table.take_for([10, 0, 2, 1], &mut into).expect("taken");
        assert_eq!(
            table.hold([10, 0, 2, 200], 1, b"late", Some(0)),
            Ok(held::waiting)
        );
    }

    #[test]
    fn a_body_too_large_is_refused_rather_than_truncated() {
        let mut table = packets::new();
        let big = [0u8; most_body_bytes + 1];
        assert_eq!(table.hold(first, 1, &big, Some(0)), Err(unheld::too_large));
        assert_eq!(table.held_count(), 0);

        let exact = [0u8; most_body_bytes];
        assert_eq!(table.hold(first, 1, &exact, Some(0)), Ok(held::waiting));
    }

    #[test]
    fn a_buffer_too_small_for_the_packet_leaves_it_waiting() {
        // Refusing to copy is not refusing to hold: a caller with no room now
        // may have room later, and taking the packet out into nowhere would
        // lose it.
        let mut table = packets::new();
        table.hold(first, 1, b"a payload", Some(0)).expect("held");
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
        assert_eq!(
            table.hold([0, 0, 0, 0], 1, b"zero", Some(0)),
            Ok(held::waiting)
        );
        assert_eq!(table.held_count(), 1);
        let mut into = [0u8; 64];
        assert_eq!(table.take_for([0, 0, 0, 0], &mut into), Some((1, 4)));
    }

    #[test]
    fn an_empty_body_is_held_and_comes_back_empty() {
        let mut table = packets::new();
        assert_eq!(table.hold(first, 9, b"", Some(0)), Ok(held::waiting));
        let mut into = [0u8; 64];
        assert_eq!(table.take_for(first, &mut into), Some((9, 0)));
    }

    #[test]
    fn a_packet_younger_than_the_wait_is_kept() {
        let mut table = packets::new();
        table.hold(first, 1, b"young", Some(1000)).expect("held");
        assert_eq!(table.expire(1000 + waits_for, waits_for), 0);
        assert!(table.waiting_for(first), "still waiting");
    }

    #[test]
    fn a_packet_older_than_the_wait_is_given_up_on() {
        let mut table = packets::new();
        table.hold(first, 1, b"old", Some(1000)).expect("held");
        assert_eq!(table.expire(1000 + waits_for + 1, waits_for), 1);
        assert!(!table.waiting_for(first));
        assert_eq!(table.held_count(), 0);
    }

    #[test]
    fn the_wait_is_a_boundary_not_a_range() {
        // Exactly `waits_for` ticks old is kept and one more is not. Written
        // down because `>` and `>=` here differ by one whole tick, which at
        // ten milliseconds apiece is the difference the boundary is about.
        for (age, expected) in [(waits_for - 1, 0), (waits_for, 0), (waits_for + 1, 1)] {
            let mut table = packets::new();
            table.hold(first, 1, b"body", Some(500)).expect("held");
            assert_eq!(table.expire(500 + age, waits_for), expected, "age {age}");
        }
    }

    #[test]
    fn a_clock_that_went_backwards_gives_up_on_nothing() {
        // Age saturates, so an earlier `now` reads as no age rather than an
        // enormous one. The alternative empties the whole table on one odd
        // reading.
        let mut table = packets::new();
        table.hold(first, 1, b"body", Some(5000)).expect("held");
        assert_eq!(table.expire(0, waits_for), 0);
        assert_eq!(table.expire(4999, waits_for), 0);
        assert!(table.waiting_for(first));
    }

    #[test]
    fn a_full_table_gives_up_on_the_waited_out_and_makes_room() {
        let mut table = packets::new();
        for index in 0..waiting {
            table
                .hold([10, 0, 2, index as u8], 1, b"body", Some(100))
                .expect("held");
        }
        // Every one of them has now waited past answering.
        let late = 100 + waits_for + 1;
        assert_eq!(
            table.hold([10, 0, 2, 200], 1, b"late", Some(late)),
            Ok(held::waiting_after_expiry(waiting))
        );
        assert!(table.waiting_for([10, 0, 2, 200]));
        assert_eq!(table.held_count(), 1, "the waited-out ones are gone");
    }

    #[test]
    fn a_full_table_of_packets_still_waiting_refuses_as_before() {
        // Expiry does not become a way to evict a packet that still has a
        // chance of being answered.
        let mut table = packets::new();
        for index in 0..waiting {
            table
                .hold([10, 0, 2, index as u8], 1, b"body", Some(100))
                .expect("held");
        }
        assert_eq!(
            table.hold([10, 0, 2, 200], 1, b"late", Some(100 + waits_for)),
            Err(unheld::no_room)
        );
        assert_eq!(table.held_count(), waiting, "nobody was evicted");
    }

    #[test]
    fn only_the_waited_out_are_given_up_on() {
        let mut table = packets::new();
        table.hold(first, 1, b"old", Some(100)).expect("held");
        table
            .hold(second, 1, b"new", Some(100 + waits_for))
            .expect("held");
        assert_eq!(table.expire(100 + waits_for + 1, waits_for), 1);
        assert!(!table.waiting_for(first), "the old one is gone");
        assert!(table.waiting_for(second), "the new one is kept");
    }

    #[test]
    fn the_longest_wait_is_the_oldest_still_waiting() {
        let mut table = packets::new();
        assert_eq!(table.longest_wait(500), None, "nothing waiting");
        table.hold(first, 1, b"older", Some(100)).expect("held");
        table.hold(second, 1, b"newer", Some(400)).expect("held");
        assert_eq!(table.longest_wait(500), Some(400));

        let mut into = [0u8; 64];
        table.take_for(first, &mut into).expect("taken");
        assert_eq!(table.longest_wait(500), Some(100), "now the newer one");
    }

    #[test]
    fn a_replaced_packet_waits_from_when_it_replaced() {
        // Otherwise a destination that keeps being written to would be given
        // up on at the age of its first packet, however fresh the latest is.
        let mut table = packets::new();
        table.hold(first, 1, b"older", Some(100)).expect("held");
        table
            .hold(first, 2, b"newer", Some(1000))
            .expect("replaced");
        assert_eq!(table.longest_wait(1000), Some(0), "as new as its newest");
        assert_eq!(
            table.expire(1000 + waits_for, waits_for),
            0,
            "not waited out"
        );
    }

    #[test]
    fn a_packet_held_with_no_clock_is_never_given_up_on_for_its_age() {
        // The bug this is written against was real and measured: the delivery
        // run holds packets before the timer is armed, and recording `0` for
        // the time made them look ancient the moment a clock started. Expiry
        // then dropped a packet whose age had never been read.
        let mut table = packets::new();
        table.hold(first, 1, b"ageless", None).expect("held");
        assert_eq!(table.expire(0, waits_for), 0);
        assert_eq!(table.expire(waits_for + 1, waits_for), 0);
        assert_eq!(
            table.expire(u64::MAX, waits_for),
            0,
            "not even at the end of time"
        );
        assert!(table.waiting_for(first));
        assert_eq!(table.held_at_an_unknown_time(), 1);
    }

    #[test]
    fn a_packet_held_with_no_clock_can_still_be_taken() {
        // Unreachable by expiry is not the same as immortal: the answer it was
        // waiting for still releases it.
        let mut table = packets::new();
        table.hold(first, 1, b"ageless", None).expect("held");
        let mut into = [0u8; 64];
        let (carrying, bytes) = table.take_for(first, &mut into).expect("taken");
        assert_eq!(carrying, 1);
        assert_eq!(&into[..bytes], b"ageless");
        assert_eq!(table.held_at_an_unknown_time(), 0);
    }

    #[test]
    fn a_packet_held_with_no_clock_can_still_be_replaced() {
        let mut table = packets::new();
        table.hold(first, 1, b"ageless", None).expect("held");
        assert_eq!(
            table.hold(first, 2, b"dated", Some(500)),
            Ok(held::replaced)
        );
        assert_eq!(table.held_at_an_unknown_time(), 0, "it has a time now");
        assert_eq!(table.expire(500 + waits_for + 1, waits_for), 1);
    }

    #[test]
    fn only_the_measurable_are_given_up_on() {
        // Both in one table and one sweep, which is how the live run shows it:
        // the knowable one goes and the unknowable one stays.
        let mut table = packets::new();
        table.hold(first, 1, b"ageless", None).expect("held");
        table.hold(second, 1, b"dated", Some(100)).expect("held");
        assert_eq!(table.expire(100 + waits_for + 1, waits_for), 1);
        assert!(table.waiting_for(first), "unknown age, kept");
        assert!(!table.waiting_for(second), "knowable age, gone");
    }

    #[test]
    fn the_longest_wait_ignores_what_cannot_be_measured() {
        let mut table = packets::new();
        table.hold(first, 1, b"ageless", None).expect("held");
        assert_eq!(table.longest_wait(5000), None, "nothing measurable waiting");
        table.hold(second, 1, b"dated", Some(4000)).expect("held");
        assert_eq!(table.longest_wait(5000), Some(1000));
    }

    #[test]
    fn a_full_table_with_no_clock_refuses_rather_than_guessing() {
        // Without a reading there is no way to tell what has waited too long,
        // and dropping somebody's packet against a guess is worse than saying
        // no.
        let mut table = packets::new();
        for index in 0..waiting {
            table
                .hold([10, 0, 2, index as u8], 1, b"body", Some(100))
                .expect("held");
        }
        assert_eq!(
            table.hold([10, 0, 2, 200], 1, b"late", None),
            Err(unheld::no_room)
        );
        assert_eq!(table.held_count(), waiting, "nobody was evicted");
    }
}
