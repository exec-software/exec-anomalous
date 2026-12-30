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
//! # The slot is not a decision
//!
//! A write goes to the copy that is not currently in use. Then a write
//! interrupted at the worst possible moment destroys the copy nobody was
//! relying on, and the one the machine would actually read is untouched.
//! Writing to the copy in use is the version of this that loses settings, and
//! it is the obvious implementation: overwrite the thing you just read.
//!
//! **Which copy is not a separate choice.** The slot is a function of the
//! sequence — even sequences live in the first, odd in the second — so there
//! is one source of truth about where a record belongs instead of two that
//! could disagree.
//!
//! Being exact about what that buys, because an earlier draft of this note was
//! not: deriving the slot is **observably equivalent** to the older rule of
//! "the copy opposite the one in use", and a control proved it by swapping one
//! for the other without failing a single test. What is new is the other half
//! — **a record whose position disagrees with its sequence is now detected on
//! read**. A caller can still write to the wrong copy; it can no longer do so
//! unnoticed. That is a weaker claim than "cannot get it wrong", and it is the
//! true one.
//!
//! This is not an idea of mine. `native_conversation_store` has derived its
//! slot from the generation's parity all along:
//! `1 + ((self.generation - 1) % 2) * (format.data_sectors + 1)`.
//! [ADR 0379](../../docs/adr/0379-two-copies-and-an-order.md) shipped a weaker
//! version of that mechanism — a slot this module *returned* and a caller was
//! trusted to use — and wrote the gap up as a limit that could not be closed
//! here. The code next door had closed it. See
//! [ADR 0384](../../docs/adr/0384-the-slot-is-not-a-decision.md).
//!
//! # Surviving on one copy is a state worth reporting
//!
//! When one half is broken and the other is fine, the machine works — and has
//! no redundancy left. If nothing says so, it runs that way until the second
//! half fails too, and then the settings are gone with no warning ever having
//! been given. So a good read still reports a broken other half, and the owner
//! can be told to expect a repair rather than a surprise.

use crate::stored_settings::{record, unreadable, what_is_there, what_was_found};

/// What marks a settings area as one of ours.
///
/// Eight bytes and then zeros, which is the shape `native_conversation_store`
/// already uses for `ANMCVOL1` / `ANMCVOL2`, and which
/// [ADR 0190](../../docs/adr/0190-qualify-native-antimatter-conversation-persistence.md)
/// records as **host-provisioned**.
pub(crate) const area_marker: [u8; 8] = *b"ANOMSET1";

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

/// Where a record carrying `sequence` belongs.
///
/// The whole alternation, as arithmetic. Consecutive sequences land in
/// different copies because consecutive numbers have different parity, not
/// because anybody remembered to alternate.
pub(crate) const fn slot_for(sequence: u64) -> slot {
    if sequence.is_multiple_of(2) {
        slot::first
    } else {
        slot::second
    }
}

/// Why a pair could not be trusted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum why_not {
    /// One record failed its own checks.
    a_record(unreadable),
    /// A record sits in the copy its sequence does not belong to. Under
    /// [`slot_for`] this cannot happen by accident, so it is evidence that
    /// something wrote without asking.
    in_the_wrong_place(slot),
    /// Two intact records whose sequences do not follow one another.
    ///
    /// Borrowed from `native_conversation_store`, whose note says it plainly:
    /// *"A torn replacement may leave an old marker on a new body."* Under the
    /// alternation the two copies always hold consecutive writes, so any other
    /// gap is evidence of a fault rather than of history.
    sequences_do_not_follow,
}

pub(crate) const fn why_not_named(why: why_not) -> &'static str {
    match why {
        why_not::a_record(_) => "a_record",
        why_not::in_the_wrong_place(_) => "in_the_wrong_place",
        why_not::sequences_do_not_follow => "sequences_do_not_follow",
    }
}

/// What the pair holds, in the same three-way shape a single record gives.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum what_the_pair_is<'a> {
    /// This medium was never prepared to hold settings, or no longer says it
    /// was. **Not** the same as a prepared medium nobody has written to:
    /// `nothing` invites a first write, and this forbids one.
    ///
    /// Only [`read_the_area`] can produce it; [`read_the_pair`] is handed two
    /// copies and is not told where they came from.
    unprovisioned,
    /// Never written. A fresh machine, and the boot defaults are correct.
    nothing,
    /// Written, and not to be trusted.
    unreadable(why_not),
    /// The later of the two, or the only one.
    settings(record<'a>),
}

/// What the pair holds, and the state of the half not being used.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct what_the_pair_holds<'a> {
    pub(crate) found: what_the_pair_is<'a>,
    /// Which copy it came from, when it came from one.
    pub(crate) from: Option<slot>,
    /// Set when the half **not** in use is broken: the machine is running on
    /// its last good copy and should say so.
    pub(crate) the_other_is_broken: Option<unreadable>,
}

/// Read one copy, holding it to the slot it is sitting in.
fn read_one(region: &[u8], sitting_in: slot) -> Result<Option<record<'_>>, why_not> {
    match what_was_found(region) {
        what_is_there::nothing => Ok(None),
        what_is_there::unreadable(why) => Err(why_not::a_record(why)),
        what_is_there::settings(found) => {
            if slot_for(found.sequence) != sitting_in {
                return Err(why_not::in_the_wrong_place(sitting_in));
            }
            Ok(Some(found))
        }
    }
}

/// Whether a marker sector says this area is ours.
///
/// Exact bytes and then nothing: the marker is read-only and host-written, so
/// there is no reason for anything else to be in there, and a sector that has
/// drifted is a sector whose owner is no longer known.
fn marked_as_ours(marker: &[u8]) -> bool {
    marker.len() >= area_marker.len()
        && marker[..area_marker.len()] == area_marker
        && marker[area_marker.len()..].iter().all(|byte| *byte == 0)
}

/// Read a whole settings area: the marker, then the pair.
///
/// Three regions, which on a device would be three consecutive sectors from a
/// host-provisioned start — the marker, the copy holding even sequences, the
/// copy holding odd. There is deliberately no constant for that layout here:
/// nothing lays out sectors yet, and a layout constant with no code behind it
/// is the same "supported in code is not present in the system" trap in
/// miniature. It arrives with the thing that uses it.
///
/// # The guest never formats
///
/// An area that is not marked is **refused, not initialised.**
/// `native_conversation_store` states the rule for its own volume — *"The
/// guest never formats or upgrades it"* — and the reason generalises:
/// **a kernel that formats an unrecognised medium is a kernel that can destroy
/// data belonging to something else.** A machine that finds no marker has
/// found somebody else's disk, or a disk nobody prepared, and in neither case
/// is writing settings onto it the right answer.
///
/// # The marker grants nothing
///
/// It says *this region is for settings*. It does not say that whoever wrote
/// what is in there was allowed to. The store next door says the same of its
/// own marker — it "grants no authority and cannot detect a rollback of the
/// entire volume" — and so does
/// [ADR 0370](../../docs/adr/0370-who-is-asking.md) of an identity:
/// possessing one is not authority. A marker is a label, and a label is not a
/// permission.
pub(crate) fn read_the_area<'a>(
    marker: &[u8],
    first: &'a [u8],
    second: &'a [u8],
) -> what_the_pair_holds<'a> {
    if !marked_as_ours(marker) {
        return what_the_pair_holds {
            found: what_the_pair_is::unprovisioned,
            from: None,
            the_other_is_broken: None,
        };
    }
    read_the_pair(first, second)
}

/// Read both copies and say what the machine remembers.
pub(crate) fn read_the_pair<'a>(first: &'a [u8], second: &'a [u8]) -> what_the_pair_holds<'a> {
    let read_first = read_one(first, slot::first);
    let read_second = read_one(second, slot::second);

    let broken = |why: why_not| what_the_pair_holds {
        found: what_the_pair_is::unreadable(why),
        from: None,
        the_other_is_broken: None,
    };
    let good = |found: record<'a>, from: slot, other: Option<unreadable>| what_the_pair_holds {
        found: what_the_pair_is::settings(found),
        from: Some(from),
        the_other_is_broken: other,
    };

    match (read_first, read_second) {
        // Never written at all.
        (Ok(None), Ok(None)) => what_the_pair_holds {
            found: what_the_pair_is::nothing,
            from: None,
            the_other_is_broken: None,
        },

        // Both intact. They must be consecutive writes.
        (Ok(Some(a)), Ok(Some(b))) => {
            if a.sequence.abs_diff(b.sequence) != 1 {
                return broken(why_not::sequences_do_not_follow);
            }
            if b.sequence > a.sequence {
                good(b, slot::second, None)
            } else {
                good(a, slot::first, None)
            }
        }

        // One written, the other never. Ordinary: the first write a machine
        // ever makes leaves exactly this.
        (Ok(Some(a)), Ok(None)) => good(a, slot::first, None),
        (Ok(None), Ok(Some(b))) => good(b, slot::second, None),

        // THE CASE THIS MODULE EXISTS FOR. One half broken, the other intact:
        // the settings survive, and the machine is down to one copy.
        (Ok(Some(a)), Err(why_not::a_record(why))) => good(a, slot::first, Some(why)),
        (Err(why_not::a_record(why)), Ok(Some(b))) => good(b, slot::second, Some(why)),

        // A record in the wrong place is not survivable the same way: it means
        // something wrote without asking, and what else it wrote is unknown.
        // The intact half is not evidence that the machine is sound.
        (Ok(Some(_)), Err(why)) | (Err(why), Ok(Some(_))) => broken(why),

        // Broken against blank. Not `nothing`: a machine with one torn copy
        // and one never-written copy has lost something, and reporting it as
        // fresh is the collapse ADR 0378 is about.
        (Err(why), Ok(None)) | (Ok(None), Err(why)) => broken(why),

        // Both broken. The settings are gone, and saying so is the only
        // honest thing left.
        (Err(first_why), Err(second_why)) => what_the_pair_holds {
            found: what_the_pair_is::unreadable(first_why),
            from: None,
            the_other_is_broken: match second_why {
                why_not::a_record(why) => Some(why),
                _ => None,
            },
        },
    }
}

/// What sequence the next write carries.
///
/// One past whatever is in use, so the copy just written is unambiguously the
/// later one. Starting from nothing, zero.
pub(crate) fn next_sequence(holds: &what_the_pair_holds<'_>) -> u64 {
    match holds.found {
        what_the_pair_is::settings(record { sequence, .. }) => sequence.saturating_add(1),
        // A pair that cannot be read starts over rather than guessing a number
        // to continue from. The copy written will be the only readable one, so
        // there is nothing for it to be compared against.
        _ => 0,
    }
}

/// Which copy the next write goes to.
///
/// Derived from the sequence it will carry, not chosen. A caller that writes
/// [`next_sequence`] into [`where_to_write`] alternates by construction; one
/// that writes it anywhere else produces a record this module reports as
/// [`why_not::in_the_wrong_place`].
pub(crate) fn where_to_write(holds: &what_the_pair_holds<'_>) -> slot {
    slot_for(next_sequence(holds))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stored_settings::frame;

    /// A record of `sequence`, in the region it belongs to.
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
            what_the_pair_is::settings(record { body, .. }) => body,
            other => panic!("expected settings, found {other:?}"),
        }
    }

    fn sequence_of(holds: &what_the_pair_holds<'_>) -> u64 {
        match holds.found {
            what_the_pair_is::settings(record { sequence, .. }) => sequence,
            other => panic!("expected settings, found {other:?}"),
        }
    }

    #[test]
    fn the_slot_follows_the_sequence_and_alternates() {
        assert_eq!(slot_for(0), slot::first);
        assert_eq!(slot_for(1), slot::second);
        for sequence in 0..32u64 {
            assert_ne!(
                slot_for(sequence),
                slot_for(sequence + 1),
                "sequence {sequence} did not alternate"
            );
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
        let bad = torn(b"allow udp", 10);
        let good = written(b"allow udp", 11);
        let holds = read_the_pair(&bad, &good);
        assert_eq!(body_of(&holds), b"allow udp");
        assert_eq!(holds.from, Some(slot::second));
        assert!(holds.the_other_is_broken.is_some());
    }

    #[test]
    fn the_later_copy_wins() {
        let older = written(b"old rules", 6);
        let newer = written(b"new rules", 7);
        assert_eq!(body_of(&read_the_pair(&older, &newer)), b"new rules");
    }

    #[test]
    fn a_write_never_goes_to_the_copy_in_use() {
        // The rule the whole mechanism is. Writing over the copy you just read
        // is the obvious implementation and the one that loses settings.
        let older = written(b"old", 2);
        let newer = written(b"new", 3);
        let holds = read_the_pair(&older, &newer);
        assert_eq!(holds.from, Some(slot::second));
        assert_eq!(where_to_write(&holds), slot::first);
    }

    #[test]
    fn where_to_write_agrees_with_the_sequence_it_will_carry() {
        // This pins an EQUIVALENCE, not a guard, and the difference matters.
        //
        // A control that replaced this derivation with the older rule -- "the
        // slot opposite the one in use" -- left all eighteen tests passing,
        // because for every consistent pair the two rules give the same
        // answer: `read_one` rejects a record whose parity disagrees with its
        // slot, so the copy in use always holds the sequence its parity
        // demands, so the opposite copy is always where the next sequence
        // belongs.
        //
        // Deriving the slot therefore buys no behaviour by itself. It removes
        // a second source of truth. **The enforcement lives entirely in the
        // read-side parity check**, which a control does break.
        let pairs = [
            (written(b"a", 0), blank),
            (written(b"a", 2), written(b"b", 3)),
            (written(b"a", 4), written(b"b", 5)),
            (blank, blank),
        ];
        for (first, second) in &pairs {
            let holds = read_the_pair(first, second);
            assert_eq!(
                where_to_write(&holds),
                slot_for(next_sequence(&holds)),
                "the slot and the sequence disagreed"
            );
        }
    }

    #[test]
    fn writes_alternate_between_the_copies() {
        // Walk several writes through the mechanism as a caller would, and
        // check that no write ever lands on the copy the machine is reading.
        let mut pair = [[0u8; 512], [0u8; 512]];
        for round in 0..8u64 {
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
        assert_eq!(sequence_of(&read_the_pair(&pair[0], &pair[1])), 7);
    }

    #[test]
    fn a_write_interrupted_at_the_worst_moment_keeps_the_settings() {
        // Simulate the failure the rule is for: the write that was in flight
        // left its target a smear, and the machine restarts.
        let mut pair = [written(b"the real rules", 2), [0u8; 512]];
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
    fn a_record_in_the_wrong_copy_is_caught() {
        // Under `slot_for` this cannot happen by accident, so it is evidence
        // that something wrote without asking -- and what else it wrote is
        // unknown, so the intact half is not evidence the machine is sound.
        let misplaced = written(b"odd sequence in the even copy", 3);
        let holds = read_the_pair(&misplaced, &blank);
        assert_eq!(
            holds.found,
            what_the_pair_is::unreadable(why_not::in_the_wrong_place(slot::first))
        );

        let good = written(b"fine", 4);
        let also_misplaced = written(b"even sequence in the odd copy", 6);
        let holds = read_the_pair(&good, &also_misplaced);
        assert_eq!(
            holds.found,
            what_the_pair_is::unreadable(why_not::in_the_wrong_place(slot::second))
        );
    }

    #[test]
    fn two_intact_records_that_do_not_follow_one_another_are_refused() {
        // Borrowed from `native_conversation_store`: "A torn replacement may
        // leave an old marker on a new body." Under the alternation the copies
        // always hold consecutive writes, so a gap is a fault, not history.
        let old = written(b"ancient", 2);
        let new = written(b"modern", 9);
        assert_eq!(
            read_the_pair(&old, &new).found,
            what_the_pair_is::unreadable(why_not::sequences_do_not_follow)
        );
    }

    #[test]
    fn consecutive_records_are_accepted_at_every_parity() {
        for earlier in 0..8u64 {
            let (a, b) = if earlier.is_multiple_of(2) {
                (written(b"a", earlier), written(b"b", earlier + 1))
            } else {
                (written(b"b", earlier + 1), written(b"a", earlier))
            };
            let holds = read_the_pair(&a, &b);
            assert_eq!(
                sequence_of(&holds),
                earlier + 1,
                "the later of {earlier} and {} was not taken",
                earlier + 1
            );
        }
    }

    #[test]
    fn two_blank_copies_are_nothing() {
        let holds = read_the_pair(&blank, &blank);
        assert_eq!(holds.found, what_the_pair_is::nothing);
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
        let lost = torn(b"lost", 0);
        let holds = read_the_pair(&lost, &blank);
        assert_ne!(
            holds.found,
            what_the_pair_is::nothing,
            "a torn pair read as fresh"
        );
        assert!(matches!(holds.found, what_the_pair_is::unreadable(_)));
    }

    #[test]
    fn both_torn_is_unreadable_and_names_both() {
        let (a, b) = (torn(b"a", 0), torn(b"b", 1));
        let holds = read_the_pair(&a, &b);
        assert!(matches!(holds.found, what_the_pair_is::unreadable(_)));
        assert_eq!(holds.from, None);
        assert!(
            holds.the_other_is_broken.is_some(),
            "the second failure was not reported"
        );
    }

    #[test]
    fn the_next_sequence_is_one_past_what_is_in_use() {
        let (later, earlier) = (written(b"x", 42), written(b"x", 41));
        let holds = read_the_pair(&later, &earlier);
        assert_eq!(next_sequence(&holds), 43);
    }

    #[test]
    fn a_sequence_at_the_top_does_not_wrap_back_to_the_beginning() {
        // Saturating rather than wrapping: a sequence that wrapped would make
        // the oldest copy look like the newest, which is the one thing the
        // number exists to prevent. Reaching this needs more writes than the
        // hardware has seconds, so it stalls rather than lies.
        let topped = written(b"x", u64::MAX);
        let holds = read_the_pair(&blank, &topped);
        assert_eq!(next_sequence(&holds), u64::MAX);
    }

    fn marker() -> [u8; 512] {
        let mut sector = [0u8; 512];
        sector[..8].copy_from_slice(&area_marker);
        sector
    }

    #[test]
    fn a_marked_area_reads_through_to_the_pair() {
        let once = written(b"rules", 0);
        let holds = read_the_area(&marker(), &once, &blank);
        assert_eq!(body_of(&holds), b"rules");
    }

    #[test]
    fn an_unmarked_area_is_refused_and_not_formatted() {
        // THE SAFETY PROPERTY. A kernel that formats an unrecognised medium is
        // a kernel that can destroy data belonging to something else, so an
        // area without a marker is refused rather than prepared.
        let once = written(b"rules", 0);

        // A blank disk nobody prepared.
        let nobodys = [0u8; 512];

        // Somebody else's disk. An earlier version of this built the foreign
        // sector with `first_chunk::<512>()` over a 27-byte string, which
        // returns `None` and fell back to zeros -- so the case silently
        // retested the blank disk and never tried a foreign marker at all.
        // Third time in three bricks that a test did not test what it said,
        // so this one checks its own fixture.
        let mut somebody_elses = [0u8; 512];
        somebody_elses[..8].copy_from_slice(b"GRUBVOL1");
        assert_ne!(
            somebody_elses[..8],
            area_marker,
            "the foreign fixture was not actually foreign"
        );

        for unmarked in [nobodys, somebody_elses] {
            let holds = read_the_area(&unmarked, &once, &blank);
            assert_eq!(
                holds.found,
                what_the_pair_is::unprovisioned,
                "an unmarked area was not refused"
            );
        }
    }

    #[test]
    fn unprovisioned_is_not_nothing() {
        // `nothing` invites a first write; `unprovisioned` forbids one. A
        // machine that confused them would write settings onto whatever disk
        // it happened to find.
        let holds = read_the_area(&[0u8; 512], &blank, &blank);
        assert_eq!(holds.found, what_the_pair_is::unprovisioned);
        assert_ne!(holds.found, what_the_pair_is::nothing);
        // Whereas a marked but never-written area is exactly `nothing`.
        let fresh = read_the_area(&marker(), &blank, &blank);
        assert_eq!(fresh.found, what_the_pair_is::nothing);
    }

    #[test]
    fn a_marker_with_anything_after_it_is_not_ours() {
        // The marker is read-only and host-written, so a sector that has
        // drifted is a sector whose owner is no longer known.
        let mut drifted = marker();
        drifted[100] = 1;
        assert_eq!(
            read_the_area(&drifted, &blank, &blank).found,
            what_the_pair_is::unprovisioned
        );
    }

    #[test]
    fn a_marker_one_byte_wrong_is_not_ours() {
        let mut wrong = marker();
        wrong[7] ^= 0x01;
        assert_eq!(
            read_the_area(&wrong, &blank, &blank).found,
            what_the_pair_is::unprovisioned
        );
    }

    #[test]
    fn a_marker_sector_too_short_to_hold_one_is_not_ours() {
        assert_eq!(
            read_the_area(&area_marker[..4], &blank, &blank).found,
            what_the_pair_is::unprovisioned
        );
    }

    #[test]
    fn a_broken_pair_in_a_marked_area_is_still_reported_as_broken() {
        // Provisioning does not launder the records: a marked area whose
        // copies are torn is unreadable, not fresh.
        let lost = torn(b"lost", 0);
        let holds = read_the_area(&marker(), &lost, &blank);
        assert!(matches!(holds.found, what_the_pair_is::unreadable(_)));
    }

    #[test]
    fn everything_is_named() {
        assert_eq!(slot_named(slot::first), "first");
        assert_eq!(slot_named(slot::second), "second");
        for why in [
            why_not::a_record(unreadable::the_sum_disagrees),
            why_not::in_the_wrong_place(slot::first),
            why_not::sequences_do_not_follow,
        ] {
            assert!(!why_not_named(why).is_empty());
        }
    }
}
