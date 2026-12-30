// Nothing shipped keeps a pair yet: there is still no device. Kept compiling
// and kept tested, like `stored_settings.rs` and `grant.rs`.
#![cfg_attr(not(test), allow(dead_code))]

//! Two copies of what a machine remembers, and which one a write may touch.
//!
//! [ADR 0378] framed a record that says whether it is intact.
//! **Detecting a torn write is not surviving one.** A record that fails its
//! own sum is a record that is gone, and if it was the only copy then so are
//! the settings — so the machine comes up having forgotten the firewall it was
//! told to run.
//!
//! [ADR 0378]: ../../docs/adr/0378-absent-unreadable-and-empty.md
//!
//! # The whole mechanism is one rule
//!
//! **A write goes to the copy that is not currently in use.** Then a write
//! interrupted at the worst possible moment destroys the copy nobody was
//! relying on, and the one the machine would actually read is untouched.
//! Writing to the copy in use is the version of this that loses settings, and
//! it is the obvious implementation: overwrite the thing you just read.
//!
//! Which is why [`where_to_write`] exists and returns the slot. A caller that
//! asks cannot get the order wrong. **A caller that does not ask still can**:
//! nothing here does the writing, so nothing here can enforce it. That is a
//! real limit of this module and not a thing to be glossed — when a device
//! arrives, the writing path has to be the only way to write, and has to ask.
//!
//! # Surviving on one copy is a state worth reporting
//!
//! When one half is broken and the other is fine, the machine works — and has
//! no redundancy left. If nothing says so, it runs that way until the second
//! half fails too, and then the settings are gone with no warning ever having
//! been given. So a good read still reports a broken other half, and the
//! owner can be told to expect a repair rather than a surprise.

use crate::stored_settings::{record, unreadable, what_is_there, what_was_found};

/// Which of the two copies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum slot {
    first,
    second,
}

pub(crate) const fn slot_named(which: slot) -> &'static str {
    match which {
        slot::first => "first",
        slot::second => "second",
    }
}

/// What the pair holds, and the state of the half not being used.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct what_the_pair_holds<'a> {
    /// The answer, in the same three-way shape a single record gives.
    pub(crate) found: what_is_there<'a>,
    /// Which copy it came from, when it came from one.
    pub(crate) from: Option<slot>,
    /// Set when the half **not** in use is broken: the machine is running on
    /// its last good copy and should say so.
    pub(crate) the_other_is_broken: Option<unreadable>,
}

/// Read both copies and say what the machine remembers.
pub(crate) fn read_the_pair<'a>(first: &'a [u8], second: &'a [u8]) -> what_the_pair_holds<'a> {
    let (read_first, read_second) = (what_was_found(first), what_was_found(second));

    match (read_first, read_second) {
        // Never written at all.
        (what_is_there::nothing, what_is_there::nothing) => what_the_pair_holds {
            found: what_is_there::nothing,
            from: None,
            the_other_is_broken: None,
        },

        // Both readable: the later one wins.
        (what_is_there::settings(a), what_is_there::settings(b)) => {
            if a.sequence == b.sequence && a.body != b.body {
                // Two copies claiming to be the same write, holding different
                // things. One of them is a lie and there is nothing here that
                // can say which: the sequence is the only evidence of order
                // and both copies present the same evidence. Choosing by slot
                // would make the machine's settings depend on which half the
                // writer happened to reach first, silently.
                return what_the_pair_holds {
                    found: what_is_there::unreadable(unreadable::the_sum_disagrees),
                    from: None,
                    the_other_is_broken: Some(unreadable::the_sum_disagrees),
                };
            }
            let (winner, which) = if b.sequence > a.sequence {
                (b, slot::second)
            } else {
                (a, slot::first)
            };
            what_the_pair_holds {
                found: what_is_there::settings(winner),
                from: Some(which),
                the_other_is_broken: None,
            }
        }

        // One readable, the other blank: written once, which is ordinary.
        (what_is_there::settings(a), what_is_there::nothing) => what_the_pair_holds {
            found: what_is_there::settings(a),
            from: Some(slot::first),
            the_other_is_broken: None,
        },
        (what_is_there::nothing, what_is_there::settings(b)) => what_the_pair_holds {
            found: what_is_there::settings(b),
            from: Some(slot::second),
            the_other_is_broken: None,
        },

        // THE CASE THIS MODULE EXISTS FOR. One half torn, the other intact:
        // the settings survive, and the machine is down to one copy.
        (what_is_there::settings(a), what_is_there::unreadable(why)) => what_the_pair_holds {
            found: what_is_there::settings(a),
            from: Some(slot::first),
            the_other_is_broken: Some(why),
        },
        (what_is_there::unreadable(why), what_is_there::settings(b)) => what_the_pair_holds {
            found: what_is_there::settings(b),
            from: Some(slot::second),
            the_other_is_broken: Some(why),
        },

        // Broken against blank. Not `nothing`: a machine with one torn copy
        // and one never-written copy has lost something, and reporting it as
        // fresh is the collapse ADR 0378 is about.
        (what_is_there::unreadable(why), what_is_there::nothing)
        | (what_is_there::nothing, what_is_there::unreadable(why)) => what_the_pair_holds {
            found: what_is_there::unreadable(why),
            from: None,
            the_other_is_broken: None,
        },

        // Both broken. The settings are gone, and saying so is the only
        // honest thing left.
        (what_is_there::unreadable(first_why), what_is_there::unreadable(second_why)) => {
            what_the_pair_holds {
                found: what_is_there::unreadable(first_why),
                from: None,
                the_other_is_broken: Some(second_why),
            }
        }
    }
}

/// Which copy the next write goes to.
///
/// The one not in use, always. When nothing is in use — both blank, or both
/// broken — the first, because there is nothing to protect.
pub(crate) fn where_to_write(holds: &what_the_pair_holds<'_>) -> slot {
    match holds.from {
        Some(slot::first) => slot::second,
        Some(slot::second) => slot::first,
        None => slot::first,
    }
}

/// What sequence the next write carries.
///
/// One past whatever is in use, so the copy just written is unambiguously the
/// later one. Starting from nothing, zero.
pub(crate) fn next_sequence(holds: &what_the_pair_holds<'_>) -> u64 {
    match holds.found {
        what_is_there::settings(record { sequence, .. }) => sequence.saturating_add(1),
        // A pair that cannot be read starts over rather than guessing a number
        // to continue from. The copy written will be the only readable one, so
        // there is nothing for it to be compared against.
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stored_settings::frame;

    fn written(body: &[u8], sequence: u64) -> [u8; 512] {
        let mut region = [0u8; 512];
        frame(body, sequence, &mut region).expect("a body that fits");
        region
    }

    fn torn(body: &[u8], sequence: u64) -> [u8; 512] {
        // The FIRST body byte. An earlier version of this helper flipped the
        // second, which for a one-byte body lands past the end of the record
        // and tears nothing -- the record stayed valid and the test that
        // expected a failure was the thing at fault, exactly as ADR 0378's
        // `bytes_past_the_record_do_not_belong_to_it` says it should be.
        assert!(!body.is_empty(), "an empty body has no byte to tear");
        let mut region = written(body, sequence);
        region[crate::stored_settings::header_bytes] ^= 0xff;
        // And the tear is real, not assumed.
        assert!(
            matches!(
                crate::stored_settings::what_was_found(&region),
                what_is_there::unreadable(_)
            ),
            "the helper did not actually tear the record"
        );
        region
    }

    const blank: [u8; 512] = [0u8; 512];

    fn body_of<'a>(holds: &what_the_pair_holds<'a>) -> &'a [u8] {
        match holds.found {
            what_is_there::settings(record { body, .. }) => body,
            other => panic!("expected settings, found {other:?}"),
        }
    }

    #[test]
    fn a_torn_copy_does_not_lose_the_settings() {
        // THE WHOLE POINT. One half destroyed mid-write, and the machine still
        // knows what it was told.
        let good = written(b"allow icmp", 4);
        let bad = torn(b"allow icmp", 5);
        let holds = read_the_pair(&good, &bad);
        assert_eq!(body_of(&holds), b"allow icmp");
        assert_eq!(holds.from, Some(slot::first));
        // And it knows it is down to one copy.
        assert!(
            holds.the_other_is_broken.is_some(),
            "surviving on one copy went unreported"
        );
    }

    #[test]
    fn it_works_in_either_order() {
        let good = written(b"allow udp", 9);
        let bad = torn(b"allow udp", 10);
        let holds = read_the_pair(&bad, &good);
        assert_eq!(body_of(&holds), b"allow udp");
        assert_eq!(holds.from, Some(slot::second));
        assert!(holds.the_other_is_broken.is_some());
    }

    #[test]
    fn the_later_copy_wins() {
        let older = written(b"old rules", 7);
        let newer = written(b"new rules", 8);
        assert_eq!(body_of(&read_the_pair(&older, &newer)), b"new rules");
        assert_eq!(body_of(&read_the_pair(&newer, &older)), b"new rules");
    }

    #[test]
    fn a_write_never_goes_to_the_copy_in_use() {
        // The rule the whole mechanism is. Writing over the copy you just read
        // is the obvious implementation and the one that loses settings.
        let older = written(b"old", 1);
        let newer = written(b"new", 2);

        let holds = read_the_pair(&older, &newer);
        assert_eq!(holds.from, Some(slot::second));
        assert_eq!(where_to_write(&holds), slot::first);

        let holds = read_the_pair(&newer, &older);
        assert_eq!(holds.from, Some(slot::first));
        assert_eq!(where_to_write(&holds), slot::second);
    }

    #[test]
    fn writes_alternate_between_the_copies() {
        // Walk several writes through the mechanism as a caller would, and
        // check that no write ever lands on the copy the machine is reading.
        let mut pair = [[0u8; 512], [0u8; 512]];
        for round in 0..6u64 {
            let holds = read_the_pair(&pair[0], &pair[1]);
            let to = where_to_write(&holds);
            let sequence = next_sequence(&holds);
            if let Some(in_use) = holds.from {
                assert_ne!(to, in_use, "round {round} wrote over the copy in use");
            }
            let mut fresh = [0u8; 512];
            frame(b"rules", sequence, &mut fresh).expect("fits");
            pair[if to == slot::first { 0 } else { 1 }] = fresh;
        }
        let holds = read_the_pair(&pair[0], &pair[1]);
        match holds.found {
            what_is_there::settings(record { sequence, .. }) => assert_eq!(sequence, 5),
            other => panic!("expected settings, found {other:?}"),
        }
    }

    #[test]
    fn a_write_interrupted_at_the_worst_moment_keeps_the_settings() {
        // Simulate the failure the rule is for: the write that was in flight
        // left its target a smear, and the machine restarts.
        let mut pair = [written(b"the real rules", 3), [0u8; 512]];
        let holds = read_the_pair(&pair[0], &pair[1]);
        let to = where_to_write(&holds);
        assert_eq!(to, slot::second);
        // The power goes out halfway through, leaving garbage.
        pair[1] = torn(b"half of the new rules", next_sequence(&holds));

        let after = read_the_pair(&pair[0], &pair[1]);
        assert_eq!(
            body_of(&after),
            b"the real rules",
            "the interrupted write took the settings with it"
        );
        assert!(after.the_other_is_broken.is_some());
    }

    #[test]
    fn two_blank_copies_are_nothing() {
        let holds = read_the_pair(&blank, &blank);
        assert_eq!(holds.found, what_is_there::nothing);
        assert_eq!(holds.from, None);
        assert_eq!(where_to_write(&holds), slot::first);
        assert_eq!(next_sequence(&holds), 0);
    }

    #[test]
    fn one_written_copy_and_one_blank_is_ordinary() {
        let once = written(b"once", 0);
        let holds = read_the_pair(&once, &blank);
        assert_eq!(body_of(&holds), b"once");
        assert_eq!(
            holds.the_other_is_broken, None,
            "a never-written second copy is not a broken one"
        );
        assert_eq!(where_to_write(&holds), slot::second);
        assert_eq!(next_sequence(&holds), 1);
    }

    #[test]
    fn a_torn_copy_against_a_blank_one_is_not_nothing() {
        // ADR 0378's collapse, one level up. Something was written here and it
        // is gone; a machine reporting that as fresh would quietly come up on
        // the boot defaults having lost what the owner decided.
        let lost = torn(b"lost", 1);
        let holds = read_the_pair(&lost, &blank);
        assert_ne!(
            holds.found,
            what_is_there::nothing,
            "a torn pair read as fresh"
        );
        assert!(matches!(holds.found, what_is_there::unreadable(_)));
    }

    #[test]
    fn both_torn_is_unreadable_and_names_both() {
        let (a, b) = (torn(b"a", 1), torn(b"b", 2));
        let holds = read_the_pair(&a, &b);
        assert!(matches!(holds.found, what_is_there::unreadable(_)));
        assert_eq!(holds.from, None);
        assert!(
            holds.the_other_is_broken.is_some(),
            "the second failure was not reported"
        );
    }

    #[test]
    fn two_copies_claiming_the_same_write_and_disagreeing_are_refused() {
        // There is no evidence here that can settle it: the sequence is the
        // only record of order and both copies present the same one. Choosing
        // by slot would make the settings depend on which half the writer
        // reached first.
        let (one, other) = (written(b"one thing", 5), written(b"another", 5));
        let holds = read_the_pair(&one, &other);
        assert!(matches!(holds.found, what_is_there::unreadable(_)));
        assert_eq!(holds.from, None);
    }

    #[test]
    fn two_copies_of_the_same_write_agreeing_are_fine() {
        // Identical copies at the same sequence are harmless -- a rewrite, or
        // a repair that filled the broken half back in.
        let (one, other) = (written(b"same", 5), written(b"same", 5));
        let holds = read_the_pair(&one, &other);
        assert_eq!(body_of(&holds), b"same");
        assert_eq!(holds.the_other_is_broken, None);
    }

    #[test]
    fn the_next_sequence_is_one_past_what_is_in_use() {
        let (later, earlier) = (written(b"x", 41), written(b"x", 40));
        let holds = read_the_pair(&later, &earlier);
        assert_eq!(next_sequence(&holds), 42);
    }

    #[test]
    fn a_sequence_at_the_top_does_not_wrap_back_to_the_beginning() {
        // Saturating rather than wrapping: a sequence that wrapped would make
        // the oldest copy look like the newest, which is the one thing the
        // number exists to prevent. Reaching this needs more writes than the
        // hardware has seconds, so it stalls rather than lies.
        let topped = written(b"x", u64::MAX);
        let holds = read_the_pair(&topped, &blank);
        assert_eq!(next_sequence(&holds), u64::MAX);
    }

    #[test]
    fn both_slots_are_named() {
        assert_eq!(slot_named(slot::first), "first");
        assert_eq!(slot_named(slot::second), "second");
    }
}
