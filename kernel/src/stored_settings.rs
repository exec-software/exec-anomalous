// Nothing shipped writes or reads one of these yet: there is no decision about
// where it would live. Kept compiling and kept tested, like `identity.rs` and
// `grant.rs`.
#![cfg_attr(not(test), allow(dead_code))]

//! What a machine remembers across a restart, as a framed record.
//!
//! [ADR 0370] needs somewhere for a grant to live, and the firewall's rules
//! already go back to what the boot path sets every time. Both want the same
//! thing: **a small amount of what the owner decided, surviving a restart.**
//!
//! [ADR 0370]: ../../docs/adr/0370-who-is-asking.md
//!
//! # This is the envelope, and not a disk format
//!
//! [ADR 0184] sets the native storage direction and freezes no disk encoding;
//! [ADR 0063]'s five-sector mechanism is explicit that its capacities "cannot
//! become filesystem, naming, path, or application-wide limits". So this is
//! **framing in memory**: a magic, a version, a length and a sum over an
//! opaque body. What the body *means*, and what device it is committed to, are
//! separate decisions that this does not take and must not be read as having
//! taken.
//!
//! [ADR 0184]: ../../docs/adr/0184-one-root-and-tagged-files.md
//! [ADR 0063]: ../../docs/adr/0063-prove-native-durable-document-storage.md
//!
//! # The whole point is a three-way answer
//!
//! Reading persisted settings has three outcomes and they are **not** two:
//!
//! - **nothing** — never written. A fresh machine. Use the boot defaults.
//! - **unreadable** — written, and wrong. Something is broken, and the owner
//!   should be told.
//! - **settings** — here they are.
//!
//! Collapsing the middle into the first is the fault this whole arc keeps
//! finding. The firewall pane has it already: an unreadable report is not an
//! empty policy, because showing no rules reads as "nothing is allowed", which
//! is the most reassuring thing a broken display can say and among the least
//! likely to be true. **A machine that cannot read its own settings must not
//! quietly behave as though it never had any.**
//!
//! # What the sum does and does not do
//!
//! It catches a torn write. It does not catch a forgery: it is the internet
//! checksum, which that module's own notes call weak, and anybody who can
//! write the region can write a correct sum over whatever they like. Settings
//! that need to resist an attacker need a signature, and [ADR 0371] records
//! that there is no signature primitive in this kernel.
//!
//! [ADR 0371]: ../../docs/adr/0371-a-grant-that-refuses-itself.md
//!
//! # Detecting a torn write is not surviving one
//!
//! A record says whether it is intact. It cannot say what to fall back on when
//! it is not: that needs a second copy and an order to write them in, which is
//! [`crate::settings_slots`]. The sequence number here is what that module
//! reads to tell two copies apart, which is why it is in the header rather
//! than beside it.

use crate::arch::internet_checksum;

/// What this version of this kernel writes.
pub(crate) const format_version: u16 = 1;

/// How a record announces itself.
pub(crate) const magic: [u8; 4] = *b"ANOs";

/// Magic, version, body length, sum, sequence.
pub(crate) const header_bytes: usize = 4 + 2 + 2 + 2 + 8;

/// The most body a record carries.
///
/// Small on purpose. This holds what the owner decided -- rules, a grant, keys
/// -- and not documents. A number that grew to hold documents would be the
/// thing [ADR 0063] prohibits, arrived at by habit.
pub(crate) const body_bytes_at_most: usize = 512 - header_bytes;

/// Why a record could not be read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum unreadable {
    /// Fewer bytes than a header.
    shorter_than_a_header,
    /// Announced itself as something else. **Not** the same as never written:
    /// see `what_is_there`.
    not_one_of_ours,
    /// Written by a later kernel. Refused rather than read hopefully: a format
    /// this one does not know is a format whose fields are not where this one
    /// would look, and reading it anyway is how settings become silently wrong
    /// rather than loudly absent.
    a_later_format(u16),
    /// Claims a body longer than what was handed over, or longer than one can
    /// be.
    says_more_than_is_there,
    /// The sum does not match. A torn write, most likely.
    the_sum_disagrees,
}

pub(crate) const fn unreadable_named(why: unreadable) -> &'static str {
    match why {
        unreadable::shorter_than_a_header => "shorter_than_a_header",
        unreadable::not_one_of_ours => "not_one_of_ours",
        unreadable::a_later_format(_) => "a_later_format",
        unreadable::says_more_than_is_there => "says_more_than_is_there",
        unreadable::the_sum_disagrees => "the_sum_disagrees",
    }
}

/// A record that read correctly.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct record<'a> {
    pub(crate) body: &'a [u8],
    /// Which write this was. Higher is later.
    ///
    /// **It lives in the header, under the sum.** Outside it, a torn write
    /// could corrupt the sequence without anything noticing, and a reader
    /// choosing between two copies would choose the wrong one while every
    /// check it made said the record was fine.
    ///
    /// Sixty-four bits because a counter that cannot wrap in the lifetime of
    /// the hardware is simpler than arithmetic that handles wrapping, and that
    /// arithmetic is famously easy to get wrong. At one write a second this
    /// outlasts the sun.
    pub(crate) sequence: u64,
}

/// What was found where settings are kept.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum what_is_there<'a> {
    /// Never written. A fresh machine, and the boot defaults are correct.
    nothing,
    /// Written, and wrong.
    unreadable(unreadable),
    /// The body, framed correctly, from a format this kernel knows.
    settings(record<'a>),
}

/// Whether every byte is zero.
///
/// # The ambiguity this leaves, named rather than papered over
///
/// A region that was never written and a region a failure filled with zeroes
/// read identically here, and no amount of framing fixes that: a record that
/// is all zeroes carries no magic to disagree with and no sum to fail. Telling
/// them apart needs a **device** that can say whether a region was ever
/// written, which is a question about storage and not about this format.
///
/// Zero is read as `nothing` rather than as `not_one_of_ours` because a fresh
/// machine is the common case by a wide margin, and reporting a brand-new
/// machine as broken would teach everybody to ignore the report — which is
/// worse than the ambiguity.
fn is_blank(region: &[u8]) -> bool {
    region.iter().all(|byte| *byte == 0)
}

/// Read a record.
pub(crate) fn what_was_found(region: &[u8]) -> what_is_there<'_> {
    // Blank first, and before the length check: a region shorter than a header
    // and entirely zero is a machine that has never written settings, not a
    // machine whose settings are truncated.
    if is_blank(region) {
        return what_is_there::nothing;
    }
    if region.len() < header_bytes {
        return what_is_there::unreadable(unreadable::shorter_than_a_header);
    }
    if region[..4] != magic {
        return what_is_there::unreadable(unreadable::not_one_of_ours);
    }
    let version = u16::from_be_bytes([region[4], region[5]]);
    if version > format_version {
        return what_is_there::unreadable(unreadable::a_later_format(version));
    }
    let claimed = u16::from_be_bytes([region[6], region[7]]) as usize;
    if claimed > body_bytes_at_most || header_bytes + claimed > region.len() {
        return what_is_there::unreadable(unreadable::says_more_than_is_there);
    }

    let framed = &region[..header_bytes + claimed];
    // The sum is read with its own field zeroed, which is what the checksum
    // module requires of every caller.
    let mut without_the_sum = [0u8; 512];
    without_the_sum[..framed.len()].copy_from_slice(framed);
    without_the_sum[8] = 0;
    without_the_sum[9] = 0;
    let wanted = u16::from_be_bytes([region[8], region[9]]);
    if internet_checksum::checksum(&without_the_sum[..framed.len()]) != wanted {
        return what_is_there::unreadable(unreadable::the_sum_disagrees);
    }

    let mut sequence = [0u8; 8];
    sequence.copy_from_slice(&region[10..18]);
    what_is_there::settings(record {
        body: &region[header_bytes..header_bytes + claimed],
        sequence: u64::from_be_bytes(sequence),
    })
}

/// Frame a body into `into`, and say how many bytes were written.
///
/// Refuses a body that will not fit rather than writing a shortened one: half
/// of what the owner decided is not a smaller version of it.
pub(crate) fn frame(body: &[u8], sequence: u64, into: &mut [u8]) -> Option<usize> {
    if body.len() > body_bytes_at_most {
        return None;
    }
    let total = header_bytes + body.len();
    if into.len() < total {
        return None;
    }
    into[..4].copy_from_slice(&magic);
    into[4..6].copy_from_slice(&format_version.to_be_bytes());
    into[6..8].copy_from_slice(&(body.len() as u16).to_be_bytes());
    into[8..10].copy_from_slice(&[0, 0]);
    into[10..18].copy_from_slice(&sequence.to_be_bytes());
    into[header_bytes..total].copy_from_slice(body);
    let sum = internet_checksum::checksum(&into[..total]);
    into[8..10].copy_from_slice(&sum.to_be_bytes());
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn framed(body: &[u8]) -> [u8; 512] {
        framed_as(body, 0)
    }

    fn framed_as(body: &[u8], sequence: u64) -> [u8; 512] {
        let mut region = [0u8; 512];
        frame(body, sequence, &mut region).expect("a body that fits");
        region
    }

    fn body_of(found: what_is_there<'_>) -> &[u8] {
        match found {
            what_is_there::settings(record { body, .. }) => body,
            other => panic!("expected settings, found {other:?}"),
        }
    }

    #[test]
    fn what_was_framed_reads_back() {
        let region = framed(b"the owner decided this");
        assert_eq!(
            what_was_found(&region),
            what_is_there::settings(record {
                body: b"the owner decided this",
                sequence: 0
            })
        );
    }

    #[test]
    fn a_blank_region_is_nothing_rather_than_broken() {
        // A fresh machine is the common case by a wide margin, and reporting a
        // brand-new machine as broken teaches everybody to ignore the report.
        assert_eq!(what_was_found(&[0u8; 512]), what_is_there::nothing);
        assert_eq!(what_was_found(&[]), what_is_there::nothing);
        assert_eq!(what_was_found(&[0, 0, 0]), what_is_there::nothing);
    }

    #[test]
    fn unreadable_is_never_reported_as_nothing() {
        // THE ONE THAT MATTERS. A machine that cannot read its own settings
        // must not quietly behave as though it never had any -- that is how a
        // firewall comes up with the wrong rules and nothing says so.
        let mut torn = framed(b"rules");
        // Inside the record. An earlier draft flipped byte 20, which is past
        // the end of a fifteen-byte record and therefore not under its sum --
        // the test was wrong and the code was right, and the property that
        // made it so is pinned in `bytes_past_the_record_do_not_belong_to_it`.
        torn[header_bytes + 1] ^= 0xff;
        let found = what_was_found(&torn);
        assert_ne!(found, what_is_there::nothing, "a torn record read as fresh");
        assert_eq!(
            found,
            what_is_there::unreadable(unreadable::the_sum_disagrees)
        );
    }

    #[test]
    fn bytes_past_the_record_do_not_belong_to_it() {
        // A record declares its own length, so whatever follows is not part of
        // it. This is not a detail: **writing a short record over a longer one
        // leaves the old tail behind**, and if that tail were under the sum
        // then every rewrite that shrank the settings would produce an
        // unreadable record -- settings lost by saving them.
        let mut region = framed(b"new and short");
        for at in (header_bytes + 13)..512 {
            region[at] = 0xde;
        }
        assert_eq!(
            what_was_found(&region),
            what_is_there::settings(record {
                body: b"new and short",
                sequence: 0
            })
        );
    }

    #[test]
    fn something_that_is_not_ours_is_not_nothing_either() {
        let mut foreign = [0u8; 512];
        foreign[..4].copy_from_slice(b"GRUB");
        foreign[7] = 1;
        assert_eq!(
            what_was_found(&foreign),
            what_is_there::unreadable(unreadable::not_one_of_ours)
        );
    }

    #[test]
    fn a_later_format_is_refused_rather_than_read_hopefully() {
        // A format this kernel does not know is a format whose fields are not
        // where this one would look.
        let mut ahead = framed(b"from the future");
        ahead[4..6].copy_from_slice(&(format_version + 1).to_be_bytes());
        assert_eq!(
            what_was_found(&ahead),
            what_is_there::unreadable(unreadable::a_later_format(format_version + 1))
        );
    }

    #[test]
    fn an_earlier_format_is_not_refused_for_being_earlier() {
        // Only LATER formats are unreadable. An earlier one this kernel still
        // knows how to read is readable, and refusing it would make every
        // upgrade lose the settings it was supposed to carry forward.
        let mut old = [0u8; 512];
        old[..4].copy_from_slice(&magic);
        old[4..6].copy_from_slice(&0u16.to_be_bytes());
        old[6..8].copy_from_slice(&5u16.to_be_bytes());
        old[header_bytes..header_bytes + 5].copy_from_slice(b"early");
        let sum = internet_checksum::checksum(&old[..header_bytes + 5]);
        old[8..10].copy_from_slice(&sum.to_be_bytes());
        assert_eq!(
            what_was_found(&old),
            what_is_there::settings(record {
                body: b"early",
                sequence: 0
            })
        );
    }

    #[test]
    fn a_record_claiming_more_than_is_there_is_refused() {
        let mut lying = framed(b"short");
        lying[6..8].copy_from_slice(&600u16.to_be_bytes());
        assert_eq!(
            what_was_found(&lying),
            what_is_there::unreadable(unreadable::says_more_than_is_there)
        );
        // And one claiming more than the region it was handed.
        let mut over = framed(b"short");
        over[6..8].copy_from_slice(&64u16.to_be_bytes());
        assert_eq!(
            what_was_found(&over[..40]),
            what_is_there::unreadable(unreadable::says_more_than_is_there)
        );
    }

    #[test]
    fn a_truncated_record_is_refused_rather_than_shortened() {
        let region = framed(b"the owner decided this");
        assert_eq!(
            what_was_found(&region[..6]),
            what_is_there::unreadable(unreadable::shorter_than_a_header)
        );
    }

    #[test]
    fn every_byte_of_the_body_is_under_the_sum() {
        // A sum that covered only part of the body would pass a torn write
        // that landed in the uncovered part, which is the quietest way for
        // settings to be wrong.
        let body = b"abcdefghijklmnopqrstuvwxyz";
        for at in 0..body.len() {
            let mut torn = framed(body);
            torn[header_bytes + at] ^= 0x01;
            assert_eq!(
                what_was_found(&torn),
                what_is_there::unreadable(unreadable::the_sum_disagrees),
                "a flipped bit at body byte {at} went unnoticed"
            );
        }
    }

    #[test]
    fn the_header_is_under_the_sum_too() {
        // Except the sum's own field, which cannot be.
        // Bytes 8 and 9 are the sum itself and cannot be under it. Everything
        // else in the header is, the sequence included -- see `record`.
        for at in [0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 13, 14, 15, 16, 17] {
            let mut torn = framed(b"body");
            torn[at] ^= 0x01;
            assert_ne!(
                what_was_found(&torn),
                what_is_there::settings(record {
                    body: b"body",
                    sequence: 0
                }),
                "a flipped bit at header byte {at} was accepted"
            );
        }
    }

    #[test]
    fn the_sequence_round_trips() {
        for sequence in [0, 1, 7, u64::MAX / 2, u64::MAX] {
            let region = framed_as(b"body", sequence);
            assert_eq!(
                what_was_found(&region),
                what_is_there::settings(record {
                    body: b"body",
                    sequence
                })
            );
        }
    }

    #[test]
    fn two_records_differing_only_in_sequence_differ() {
        // What `settings_slots` leans on: the body alone cannot say which copy
        // is later, so the sequence has to be readable and has to differ.
        let first = framed_as(b"same body", 4);
        let second = framed_as(b"same body", 5);
        assert_ne!(what_was_found(&first), what_was_found(&second));
        assert_eq!(
            body_of(what_was_found(&first)),
            body_of(what_was_found(&second))
        );
    }

    #[test]
    fn a_body_that_does_not_fit_is_refused_rather_than_shortened() {
        // Half of what the owner decided is not a smaller version of it.
        let too_much = [7u8; body_bytes_at_most + 1];
        let mut region = [0u8; 512];
        assert_eq!(frame(&too_much, 0, &mut region), None);
        // And nothing was written on the way to refusing.
        assert!(is_blank(&region), "a refused frame still wrote something");
    }

    #[test]
    fn framing_into_too_small_a_place_is_refused() {
        let mut tiny = [0u8; 8];
        assert_eq!(frame(b"body", 0, &mut tiny), None);
        assert!(is_blank(&tiny));
    }

    #[test]
    fn an_empty_body_is_a_real_record_and_not_nothing() {
        // "The owner decided nothing in particular" is a decision, and a
        // different one from "this machine has never been set up".
        let region = framed(b"");
        assert_eq!(
            what_was_found(&region),
            what_is_there::settings(record {
                body: b"",
                sequence: 0
            })
        );
        assert_ne!(what_was_found(&region), what_is_there::nothing);
    }

    #[test]
    fn the_largest_body_that_fits_round_trips() {
        let full = [0xa5u8; body_bytes_at_most];
        let region = framed(&full);
        assert_eq!(
            what_was_found(&region),
            what_is_there::settings(record {
                body: &full,
                sequence: 0
            })
        );
    }

    #[test]
    fn every_refusal_is_named() {
        for why in [
            unreadable::shorter_than_a_header,
            unreadable::not_one_of_ours,
            unreadable::a_later_format(9),
            unreadable::says_more_than_is_there,
            unreadable::the_sum_disagrees,
        ] {
            assert!(!unreadable_named(why).is_empty());
        }
    }
}
