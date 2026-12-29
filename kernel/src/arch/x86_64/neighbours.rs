//! Who is where on this segment.
//!
//! [ADR 0331](../../../../docs/adr/0331-the-frame-says-what-it-is.md) let the
//! kernel learn the gateway's hardware address and then threw it away when the
//! call returned. Keeping it is the first thing above the device that needs
//! **state** rather than only bytes, and state is where a network stack gets
//! its first opportunity to be lied to.
//!
//! # Only what was asked for
//!
//! The rule this is built around. A host that volunteers an address nobody
//! asked about is how a cache gets poisoned: whoever speaks last becomes the
//! holder of an address, and every packet meant for a host goes to them
//! instead. So a question is recorded before it is sent, and an answer is
//! remembered **only** if it answers the outstanding question.
//!
//! That is not complete protection -- something that can see the question can
//! race the answer -- and nothing here claims otherwise. It removes the case
//! that needs no timing and no visibility at all, which is the one a segment
//! hands out for free.
//!
//! # Nothing expires
//!
//! Deliberately, and not for want of trying. There is a monotonic clock, but
//! it advances from timer interrupts, and in this kernel's boot the network
//! work happens at `lib.rs:234` while interrupts are armed at `lib.rs:564` --
//! three hundred lines later. During everything this module does, no timer has
//! fired and the clock reads zero.
//!
//! An expiry keyed to that clock would be a field that never changes: code
//! that looks like it ages entries and does not. Better to say an address is
//! kept until something replaces it, and to come back when there is a clock
//! this layer can read.

use super::address_resolution::{reply, resolution};

/// How many hosts are remembered.
///
/// Eight. A segment with a gateway on it needs one, so this is not sized from
/// need; it is sized so that replacing an entry happens in a test rather than
/// never happening at all.
pub(super) const remembered: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct neighbour {
    protocol: [u8; 4],
    hardware: [u8; 6],
    /// Which entry is oldest, for choosing one to replace.
    ///
    /// A counter and **not a time**: it says what order things were learned
    /// in, which is all that is needed to pick the oldest, and it says nothing
    /// whatever about how long ago. Naming it `order` rather than `at` is the
    /// whole of the distinction, and the distinction matters because a field
    /// called `at` invites someone to expire against it.
    order: u32,
}

/// What came of being told something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum learned {
    /// A host that was not known before.
    remembered,
    /// A host that was known, at the address already held.
    confirmed,
    /// A host that was known, at a **different** address. Told apart from
    /// `confirmed` because a changed address is the interesting case: it is
    /// either a host that moved or somebody claiming one that did not.
    moved,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum learning_error {
    /// Not an answer: a question, or something else.
    not_an_answer,
    /// An answer to a question this kernel did not ask. The one this module
    /// exists to refuse.
    not_asked_for,
    /// An answer naming an address nothing can be sent to.
    unusable_address,
}

pub(super) const fn learning_named(error: learning_error) -> &'static str {
    match error {
        learning_error::not_an_answer => "not_an_answer",
        learning_error::not_asked_for => "not_asked_for",
        learning_error::unusable_address => "unusable_address",
    }
}

/// Who is where, and what was asked.
pub(super) struct neighbours {
    entries: [Option<neighbour>; remembered],
    /// The question outstanding, if any.
    asked: Option<[u8; 4]>,
    next_order: u32,
}

impl neighbours {
    pub(super) const fn new() -> Self {
        Self {
            entries: [None; remembered],
            asked: None,
            next_order: 0,
        }
    }

    /// Record a question before it goes out.
    ///
    /// One at a time. A second question replaces the first, which is a real
    /// limitation and is written down rather than hidden: a stack that wants
    /// to resolve two addresses at once will have to keep more than one, and
    /// the first thing that wants it can say what shape it needs.
    pub(super) fn ask(&mut self, protocol: [u8; 4]) {
        self.asked = Some(protocol);
    }

    /// What is outstanding.
    pub(super) fn asked_about(&self) -> Option<[u8; 4]> {
        self.asked
    }

    /// Be told something, and decide whether to believe it.
    pub(super) fn learn(&mut self, said: &resolution) -> Result<learned, learning_error> {
        if said.operation != reply {
            return Err(learning_error::not_an_answer);
        }
        // The rule. An answer about anything other than the outstanding
        // question is refused, and so is any answer at all when nothing was
        // asked -- which is the unsolicited case.
        if self.asked != Some(said.sender_protocol) {
            return Err(learning_error::not_asked_for);
        }
        if said.sender_hardware == [0; 6] || said.sender_hardware == [0xff; 6] {
            return Err(learning_error::unusable_address);
        }

        // Answered, so the question is no longer outstanding. Clearing it is
        // what stops one question from being answered twice -- by two
        // different hosts, each overwriting the other.
        self.asked = None;
        let order = self.next_order;
        self.next_order = self.next_order.wrapping_add(1);

        if let Some(found) = self.slot_holding(said.sender_protocol) {
            let was = self.entries[found].expect("a slot that holds an address");
            self.entries[found] = Some(neighbour {
                protocol: said.sender_protocol,
                hardware: said.sender_hardware,
                order,
            });
            return Ok(if was.hardware == said.sender_hardware {
                learned::confirmed
            } else {
                learned::moved
            });
        }

        let slot = self.free_slot().unwrap_or_else(|| self.oldest_slot());
        self.entries[slot] = Some(neighbour {
            protocol: said.sender_protocol,
            hardware: said.sender_hardware,
            order,
        });
        Ok(learned::remembered)
    }

    /// Where to send to, for a host whose address is known.
    pub(super) fn look_up(&self, protocol: [u8; 4]) -> Option<[u8; 6]> {
        self.slot_holding(protocol)
            .and_then(|slot| self.entries[slot])
            .map(|found| found.hardware)
    }

    /// How many hosts are known.
    pub(super) fn known(&self) -> usize {
        self.entries.iter().filter(|entry| entry.is_some()).count()
    }

    fn slot_holding(&self, protocol: [u8; 4]) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.is_some_and(|held| held.protocol == protocol))
    }

    fn free_slot(&self) -> Option<usize> {
        self.entries.iter().position(|entry| entry.is_none())
    }

    /// The entry to replace when every slot is taken.
    ///
    /// The one learned longest ago. Not the one used longest ago, which would
    /// be the better policy and needs every lookup to write: that is a change
    /// whose effect could be measured by something that actually fills this
    /// table, and nothing does yet.
    ///
    /// The comparison is on the difference rather than on the counters
    /// themselves, so that it stays right when `next_order` wraps.
    fn oldest_slot(&self) -> usize {
        let mut oldest = 0;
        let mut largest_age = 0u32;
        for (slot, entry) in self.entries.iter().enumerate() {
            if let Some(held) = entry {
                let age = self.next_order.wrapping_sub(held.order);
                if age >= largest_age {
                    largest_age = age;
                    oldest = slot;
                }
            }
        }
        oldest
    }
}

#[cfg(test)]
mod tests {
    use super::super::address_resolution::request;
    use super::*;

    const gateway: [u8; 6] = [0x52, 0x55, 0x0a, 0x00, 0x02, 0x02];
    const elsewhere: [u8; 6] = [0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff];
    const theirs: [u8; 4] = [10, 0, 2, 2];
    const ours: [u8; 4] = [10, 0, 2, 15];

    fn answer(from: [u8; 4], at: [u8; 6]) -> resolution {
        resolution {
            operation: reply,
            sender_hardware: at,
            sender_protocol: from,
            target_hardware: [0x52, 0x54, 0x00, 0x12, 0x34, 0x56],
            target_protocol: ours,
        }
    }

    #[test]
    fn an_answer_to_the_question_that_was_asked_is_remembered() {
        let mut known = neighbours::new();
        assert_eq!(known.look_up(theirs), None);
        known.ask(theirs);
        assert_eq!(
            known.learn(&answer(theirs, gateway)),
            Ok(learned::remembered)
        );
        assert_eq!(known.look_up(theirs), Some(gateway));
        assert_eq!(known.known(), 1);
    }

    #[test]
    fn an_answer_nobody_asked_for_is_refused() {
        // The case this module exists for: a host volunteering an address
        // becomes the holder of it, and every packet for that host goes to
        // them instead.
        let mut known = neighbours::new();
        assert_eq!(
            known.learn(&answer(theirs, elsewhere)),
            Err(learning_error::not_asked_for)
        );
        assert_eq!(known.look_up(theirs), None);
        assert_eq!(known.known(), 0);
    }

    #[test]
    fn an_answer_about_a_different_host_is_refused() {
        // Asked about one address, answered about another. Volunteering under
        // cover of a question that was asked.
        let mut known = neighbours::new();
        known.ask(theirs);
        assert_eq!(
            known.learn(&answer([10, 0, 2, 99], elsewhere)),
            Err(learning_error::not_asked_for)
        );
        assert_eq!(known.look_up([10, 0, 2, 99]), None);
        // And the question is still outstanding: a refused answer must not
        // consume it, or one bogus frame would stop the real answer being
        // believed.
        assert_eq!(known.asked_about(), Some(theirs));
        assert_eq!(
            known.learn(&answer(theirs, gateway)),
            Ok(learned::remembered)
        );
    }

    #[test]
    fn a_second_answer_to_one_question_is_refused() {
        // Two hosts answering the same question, the second overwriting the
        // first. Answering clears the question, so only the first is believed.
        let mut known = neighbours::new();
        known.ask(theirs);
        assert_eq!(
            known.learn(&answer(theirs, gateway)),
            Ok(learned::remembered)
        );
        assert_eq!(
            known.learn(&answer(theirs, elsewhere)),
            Err(learning_error::not_asked_for)
        );
        assert_eq!(known.look_up(theirs), Some(gateway));
    }

    #[test]
    fn a_question_is_not_mistaken_for_an_answer() {
        let mut known = neighbours::new();
        known.ask(theirs);
        let mut asking = answer(theirs, gateway);
        asking.operation = request;
        assert_eq!(known.learn(&asking), Err(learning_error::not_an_answer));
        assert_eq!(known.known(), 0);
    }

    #[test]
    fn an_address_nothing_can_be_sent_to_is_refused() {
        for unusable in [[0u8; 6], [0xff; 6]] {
            let mut known = neighbours::new();
            known.ask(theirs);
            assert_eq!(
                known.learn(&answer(theirs, unusable)),
                Err(learning_error::unusable_address),
                "{unusable:?}"
            );
            assert_eq!(known.known(), 0);
        }
    }

    #[test]
    fn being_told_the_same_thing_twice_confirms_rather_than_duplicates() {
        let mut known = neighbours::new();
        known.ask(theirs);
        assert_eq!(
            known.learn(&answer(theirs, gateway)),
            Ok(learned::remembered)
        );
        known.ask(theirs);
        assert_eq!(
            known.learn(&answer(theirs, gateway)),
            Ok(learned::confirmed)
        );
        assert_eq!(known.known(), 1, "one host, not two entries for it");
    }

    #[test]
    fn a_host_that_answers_from_a_new_address_is_reported_as_moved() {
        // Legitimate when a host's hardware is replaced, and the shape of a
        // successful race when it is not. Reported differently from a
        // confirmation precisely so the two are not the same event.
        let mut known = neighbours::new();
        known.ask(theirs);
        known.learn(&answer(theirs, gateway)).unwrap();
        known.ask(theirs);
        assert_eq!(known.learn(&answer(theirs, elsewhere)), Ok(learned::moved));
        assert_eq!(known.look_up(theirs), Some(elsewhere));
        assert_eq!(known.known(), 1);
    }

    /// Fill every slot with a distinct host.
    fn fill(known: &mut neighbours) {
        for host in 0..remembered {
            let protocol = [10, 0, 2, 100 + host as u8];
            known.ask(protocol);
            known
                .learn(&answer(protocol, [1, 2, 3, 4, 5, host as u8]))
                .expect("a host");
        }
        assert_eq!(known.known(), remembered);
    }

    #[test]
    fn a_full_table_replaces_the_host_learned_longest_ago() {
        // Not reachable on the backend this kernel is tested against -- it
        // presents one gateway -- so this is the only place the policy is
        // exercised at all, which is why it is exercised exhaustively.
        let mut known = neighbours::new();
        fill(&mut known);
        let first = [10, 0, 2, 100];
        assert_eq!(known.look_up(first), Some([1, 2, 3, 4, 5, 0]));

        let ninth = [10, 0, 2, 200];
        known.ask(ninth);
        assert_eq!(
            known.learn(&answer(ninth, gateway)),
            Ok(learned::remembered)
        );
        assert_eq!(known.known(), remembered, "still eight, not nine");
        assert_eq!(known.look_up(ninth), Some(gateway), "the new host is known");
        assert_eq!(
            known.look_up(first),
            None,
            "the oldest was the one replaced"
        );
        // And everything else survived.
        for host in 1..remembered {
            let protocol = [10, 0, 2, 100 + host as u8];
            assert_eq!(known.look_up(protocol), Some([1, 2, 3, 4, 5, host as u8]));
        }
    }

    #[test]
    fn replacement_stays_right_when_the_counter_wraps() {
        // The counter is a u32 that wraps. Comparing counters directly would
        // make the newest entry look oldest for one insertion after the wrap,
        // and replace the wrong host; comparing differences does not.
        let mut known = neighbours::new();
        known.next_order = u32::MAX - 2;
        fill(&mut known);
        assert!(
            known.next_order < 8,
            "the counter wrapped: {}",
            known.next_order
        );

        let first = [10, 0, 2, 100];
        let ninth = [10, 0, 2, 200];
        known.ask(ninth);
        known.learn(&answer(ninth, gateway)).unwrap();
        assert_eq!(
            known.look_up(first),
            None,
            "the oldest was still the oldest"
        );
        assert_eq!(known.look_up(ninth), Some(gateway));
        assert_eq!(known.known(), remembered);
    }

    #[test]
    fn a_refused_answer_never_replaces_anything_in_a_full_table() {
        let mut known = neighbours::new();
        fill(&mut known);
        // Nothing outstanding, so this is unsolicited.
        assert_eq!(
            known.learn(&answer([10, 0, 2, 200], gateway)),
            Err(learning_error::not_asked_for)
        );
        assert_eq!(known.known(), remembered);
        for host in 0..remembered {
            let protocol = [10, 0, 2, 100 + host as u8];
            assert_eq!(known.look_up(protocol), Some([1, 2, 3, 4, 5, host as u8]));
        }
    }

    #[test]
    fn asking_again_replaces_the_question_rather_than_keeping_both() {
        // A stated limitation, pinned so that changing it is a decision and
        // not an accident: one question is outstanding at a time.
        let mut known = neighbours::new();
        known.ask(theirs);
        known.ask([10, 0, 2, 3]);
        assert_eq!(known.asked_about(), Some([10, 0, 2, 3]));
        assert_eq!(
            known.learn(&answer(theirs, gateway)),
            Err(learning_error::not_asked_for),
            "the first question is no longer outstanding"
        );
    }

    #[test]
    fn nothing_is_known_to_begin_with() {
        let known = neighbours::new();
        assert_eq!(known.known(), 0);
        assert_eq!(known.asked_about(), None);
        assert_eq!(known.look_up(theirs), None);
    }

    #[test]
    fn every_refusal_is_named_distinctly() {
        let named = [
            learning_named(learning_error::not_an_answer),
            learning_named(learning_error::not_asked_for),
            learning_named(learning_error::unusable_address),
        ];
        for (index, one) in named.iter().enumerate() {
            assert!(!one.is_empty());
            for other in &named[index + 1..] {
                assert_ne!(one, other);
            }
        }
    }
}
