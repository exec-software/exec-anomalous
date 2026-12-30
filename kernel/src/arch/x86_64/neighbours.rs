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
/// How long to wait for an answer before asking again, in timer ticks.
///
/// A quarter of the span a packet is given to wait, so a question gets asked
/// four times before the packet waiting on it is given up on. Any coarser and
/// a silent first question would cost the packet its whole life.
pub(super) const ask_again_after: u64 = 25;

/// How many times one question is asked before this host stops asking.
///
/// Four, which at the interval above fills the span a packet waits. Asking
/// forever would keep a question outstanding for an address nobody holds,
/// and the packet behind it is given up on regardless.
pub(super) const asks_at_most: u8 = 4;

/// How many questions may be outstanding at once.
///
/// Was **one**, and that one slot was the constraint named in 0342 and left
/// alone by 0348. It did not survive the idle loop reading answers: releasing
/// a packet on an answer re-sends it, a re-send asks, and that ask **stole the
/// slot from an unrelated question**, which then went un-retried. Two
/// demonstrations could not run in one image, and the reason was not either of
/// them.
///
/// Four, matching the packets that can wait: a question exists to free a
/// waiting packet, so fewer questions than packets would make a packet wait
/// for a question nothing could hold.
pub(super) const questions_at_once: usize = 4;

/// A question this host has put to the segment and not yet had answered.
#[derive(Clone, Copy)]
struct question {
    about: [u8; 4],
    /// When it was last asked, and how many times.
    ///
    /// `None` for the time means it was asked when no clock could be read, so
    /// nothing can be said about how long it has been outstanding -- and such a
    /// question is never re-asked on a schedule, because there is no schedule
    /// to put it on. The same rule as a held packet's unknown age.
    asked_at: Option<u64>,
    asked_times: u8,
}

pub(super) struct neighbours {
    entries: [Option<neighbour>; remembered],
    /// The questions outstanding.
    questions: [Option<question>; questions_at_once],
    next_order: u32,
}

impl neighbours {
    pub(super) const fn new() -> Self {
        Self {
            entries: [None; remembered],
            questions: [None; questions_at_once],
            next_order: 0,
        }
    }

    /// Record a question before it goes out.
    ///
    /// One at a time. A second question replaces the first, which is a real
    /// limitation and is written down rather than hidden: a stack that wants
    /// to resolve two addresses at once will have to keep more than one, and
    /// the first thing that wants it can say what shape it needs.
    pub(super) fn ask(&mut self, protocol: [u8; 4], now: Option<u64>) {
        // The same question again keeps its count, which is what stops this
        // host asking about one address for ever.
        if let Some(held) = self.question_slot(protocol) {
            let asked = self.questions[held].as_mut().expect("an asked question");
            asked.asked_times = asked.asked_times.saturating_add(1);
            asked.asked_at = now;
            return;
        }
        let fresh = question {
            about: protocol,
            asked_at: now,
            asked_times: 1,
        };
        if let Some(free) = self.questions.iter().position(Option::is_none) {
            self.questions[free] = Some(fresh);
            return;
        }
        // Every slot taken. The one asked most often goes, because it is the
        // one closest to being given up on anyway -- and ties break on the
        // oldest reading, so a question asked when no clock could be read is
        // dropped before one that can still be timed.
        let mut worst = 0;
        for (at, held) in self.questions.iter().enumerate() {
            let held = held.as_ref().expect("a full table");
            let best = self.questions[worst].as_ref().expect("a full table");
            let readable = (held.asked_times, held.asked_at.is_none());
            let standing = (best.asked_times, best.asked_at.is_none());
            if readable > standing {
                worst = at;
            }
        }
        self.questions[worst] = Some(fresh);
    }

    /// Which slot holds the question about `protocol`.
    fn question_slot(&self, protocol: [u8; 4]) -> Option<usize> {
        self.questions
            .iter()
            .position(|held| matches!(held, Some(asked) if asked.about == protocol))
    }

    /// A question that it is time to ask again, if there is one.
    ///
    /// `None` when nothing is outstanding, when none has waited long enough,
    /// when those that have are asked as often as they are going to be, or
    /// when they were asked at a time nobody can measure.
    pub(super) fn question_due(&self, now: u64) -> Option<[u8; 4]> {
        self.questions.iter().flatten().find_map(|asked| {
            let asked_at = asked.asked_at?;
            if asked.asked_times >= asks_at_most {
                return None;
            }
            if now.saturating_sub(asked_at) < ask_again_after {
                return None;
            }
            Some(asked.about)
        })
    }

    /// How many times the question asked most often has been asked.
    pub(super) fn asked_times(&self) -> u8 {
        self.questions
            .iter()
            .flatten()
            .map(|asked| asked.asked_times)
            .max()
            .unwrap_or_default()
    }

    /// How many questions are outstanding.
    pub(super) fn questions_outstanding(&self) -> usize {
        self.questions.iter().flatten().count()
    }

    /// What is outstanding, if anything.
    pub(super) fn asked_about(&self) -> Option<[u8; 4]> {
        self.questions.iter().flatten().next().map(|a| a.about)
    }

    /// Be told something, and decide whether to believe it.
    pub(super) fn learn(&mut self, said: &resolution) -> Result<learned, learning_error> {
        if said.operation != reply {
            return Err(learning_error::not_an_answer);
        }
        // The rule. An answer about anything other than the outstanding
        // question is refused, and so is any answer at all when nothing was
        // asked -- which is the unsolicited case.
        let Some(answered) = self.question_slot(said.sender_protocol) else {
            return Err(learning_error::not_asked_for);
        };
        if said.sender_hardware == [0; 6] || said.sender_hardware == [0xff; 6] {
            return Err(learning_error::unusable_address);
        }

        // Answered, so the question is no longer outstanding. Clearing it is
        // what stops one question from being answered twice -- by two
        // different hosts, each overwriting the other.
        // Only the question that was answered. Clearing the whole table here
        // is what the single slot amounted to, and it meant an answer about
        // one address cancelled the retry of every other.
        self.questions[answered] = None;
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
        known.ask(theirs, Some(0));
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
        known.ask(theirs, Some(0));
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
        known.ask(theirs, Some(0));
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
        known.ask(theirs, Some(0));
        let mut asking = answer(theirs, gateway);
        asking.operation = request;
        assert_eq!(known.learn(&asking), Err(learning_error::not_an_answer));
        assert_eq!(known.known(), 0);
    }

    #[test]
    fn an_address_nothing_can_be_sent_to_is_refused() {
        for unusable in [[0u8; 6], [0xff; 6]] {
            let mut known = neighbours::new();
            known.ask(theirs, Some(0));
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
        known.ask(theirs, Some(0));
        assert_eq!(
            known.learn(&answer(theirs, gateway)),
            Ok(learned::remembered)
        );
        known.ask(theirs, Some(0));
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
        known.ask(theirs, Some(0));
        known.learn(&answer(theirs, gateway)).unwrap();
        known.ask(theirs, Some(0));
        assert_eq!(known.learn(&answer(theirs, elsewhere)), Ok(learned::moved));
        assert_eq!(known.look_up(theirs), Some(elsewhere));
        assert_eq!(known.known(), 1);
    }

    /// Fill every slot with a distinct host.
    fn fill(known: &mut neighbours) {
        for host in 0..remembered {
            let protocol = [10, 0, 2, 100 + host as u8];
            known.ask(protocol, Some(0));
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
        known.ask(ninth, Some(0));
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
        known.ask(ninth, Some(0));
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
    fn asking_again_keeps_both_questions() {
        // This REVERSES what was pinned here before as a stated limitation.
        // One slot did not survive the idle loop reading answers: releasing a
        // packet on an answer re-sends it, the re-send asks, and that ask
        // stole the slot from an unrelated question, which then went
        // un-retried.
        let mut known = neighbours::new();
        known.ask(theirs, Some(0));
        known.ask([10, 0, 2, 3], Some(0));
        assert_eq!(known.questions_outstanding(), 2);
        assert!(
            known.learn(&answer(theirs, gateway)).is_ok(),
            "the first question is still outstanding"
        );
    }

    #[test]
    fn an_answer_clears_only_the_question_it_answers() {
        // The defect the single slot amounted to: an answer about one address
        // cancelled the retry of every other.
        let mut known = neighbours::new();
        known.ask(theirs, Some(0));
        known.ask([10, 0, 2, 3], Some(0));
        known.learn(&answer(theirs, gateway)).expect("an answer");
        assert_eq!(known.questions_outstanding(), 1);
        assert_eq!(known.asked_about(), Some([10, 0, 2, 3]), "the other one");
    }

    #[test]
    fn more_questions_than_slots_drops_the_one_asked_most_often() {
        // The one closest to being given up on anyway.
        let mut known = neighbours::new();
        for slot in 0..questions_at_once {
            known.ask([10, 0, 2, 10 + slot as u8], Some(0));
        }
        // Ask the first one twice more, so it is the one asked most often.
        known.ask([10, 0, 2, 10], Some(0));
        known.ask([10, 0, 2, 10], Some(0));
        assert_eq!(known.questions_outstanding(), questions_at_once);
        known.ask([10, 0, 2, 99], Some(0));
        assert_eq!(known.questions_outstanding(), questions_at_once);
        assert_eq!(
            known.learn(&answer([10, 0, 2, 10], gateway)),
            Err(learning_error::not_asked_for),
            "the one asked most often made way"
        );
        assert!(
            known.learn(&answer([10, 0, 2, 99], gateway)).is_ok(),
            "the newcomer is outstanding"
        );
    }

    #[test]
    fn a_question_with_no_readable_time_makes_way_before_one_that_has_one() {
        // A question nothing can time is never re-asked on a schedule, so it
        // is the least useful thing in a full table.
        let mut known = neighbours::new();
        known.ask([10, 0, 2, 10], None);
        for slot in 1..questions_at_once {
            known.ask([10, 0, 2, 10 + slot as u8], Some(0));
        }
        known.ask([10, 0, 2, 99], Some(0));
        assert_eq!(
            known.learn(&answer([10, 0, 2, 10], gateway)),
            Err(learning_error::not_asked_for),
            "the untimeable one made way"
        );
    }

    #[test]
    fn a_question_that_can_be_asked_again_is_found_past_the_first_slot() {
        // `question_due` scans: a due question behind a not-due one must still
        // be found, or a full table would retry nothing.
        let mut known = neighbours::new();
        known.ask([10, 0, 2, 10], None); // never due, and first in the table
        known.ask(theirs, Some(0));
        assert_eq!(known.question_due(ask_again_after), Some(theirs));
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

    #[test]
    fn a_question_just_asked_is_not_due_again() {
        let mut known = neighbours::new();
        known.ask(theirs, Some(1000));
        assert_eq!(known.question_due(1000), None);
        assert_eq!(known.question_due(1000 + ask_again_after - 1), None);
    }

    #[test]
    fn a_question_unanswered_for_long_enough_is_due_again() {
        let mut known = neighbours::new();
        known.ask(theirs, Some(1000));
        assert_eq!(known.question_due(1000 + ask_again_after), Some(theirs));
    }

    #[test]
    fn a_question_is_only_asked_so_many_times() {
        // Asking forever would keep a question outstanding for an address
        // nobody holds, and the packet behind it is given up on regardless.
        let mut known = neighbours::new();
        let mut at = 1000;
        for time in 1..=asks_at_most {
            known.ask(theirs, Some(at));
            assert_eq!(known.asked_times(), time);
            at += ask_again_after;
        }
        assert_eq!(known.question_due(at), None, "asked as often as it will be");
    }

    #[test]
    fn asking_about_somewhere_else_starts_the_count_over() {
        let mut known = neighbours::new();
        known.ask(theirs, Some(1000));
        known.ask(theirs, Some(1025));
        assert_eq!(known.asked_times(), 2);
        known.ask([10, 0, 2, 77], Some(1050));
        assert_eq!(
            known
                .question_slot([10, 0, 2, 77])
                .map(|at| known.questions[at].expect("a question").asked_times),
            Some(1),
            "a different question, asked once, alongside the first"
        );
        assert_eq!(known.asked_times(), 2, "the first is still asked twice");
    }

    #[test]
    fn a_question_asked_with_no_clock_is_never_due() {
        // The same rule as a held packet's unknown age: there is no schedule to
        // put it on, so it is not re-asked on one. It is still outstanding, and
        // an answer to it is still believed.
        let mut known = neighbours::new();
        known.ask(theirs, None);
        assert_eq!(known.question_due(0), None);
        assert_eq!(known.question_due(u64::MAX), None);
        assert_eq!(known.asked_about(), Some(theirs), "still outstanding");
    }

    #[test]
    fn being_answered_stops_the_asking() {
        let mut known = neighbours::new();
        known.ask(theirs, Some(1000));
        let said = resolution {
            operation: reply,
            sender_hardware: gateway,
            sender_protocol: theirs,
            target_hardware: [0; 6],
            target_protocol: ours,
        };
        known.learn(&said).expect("believed");
        assert_eq!(known.question_due(1000 + ask_again_after), None);
        assert_eq!(known.asked_times(), 0);
        assert_eq!(known.asked_about(), None);
    }

    #[test]
    fn nothing_outstanding_is_never_due() {
        let known = neighbours::new();
        assert_eq!(known.question_due(u64::MAX), None);
        assert_eq!(known.asked_times(), 0);
    }

    #[test]
    fn the_retry_budget_fills_the_span_a_packet_waits() {
        // The two numbers have to agree or the retry is pointless: asking four
        // times every quarter-span covers the whole span, so a packet is never
        // given up on before its question has had every chance.
        use super::super::waiting_packets::waits_for;
        assert_eq!(ask_again_after * u64::from(asks_at_most), waits_for);
    }
}
