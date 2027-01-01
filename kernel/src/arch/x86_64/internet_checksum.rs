//! The sum every internet header carries.
//!
//! IPv4 and ICMP both protect themselves with the same arithmetic: add the
//! data as 16-bit big-endian words, fold the carries back in, and keep the
//! one's complement. It is a weak check and a universal one, and getting it
//! wrong is the quietest possible failure — a header with a bad sum is
//! discarded by the receiver without complaint, so nothing arrives and nothing
//! says why.
//!
//! This is its own module because the arithmetic has exactly two subtleties
//! and both are easy to get wrong and invisible when wrong: the carry has to
//! be folded back into the low sixteen bits, repeatedly, and an odd-length
//! input has to be treated as though it ended in a zero byte without that byte
//! being counted in the length.

/// The one's-complement sum of `data`, folded and complemented.
///
/// The result is what goes in a checksum field, which is why the field itself
/// must be zero while this reads it.
///
/// Reachable outside `arch` because a second, unrelated thing needs the same
/// arithmetic: what a machine remembers across a restart carries a sum over
/// itself. Two implementations of something this module's own notes call easy
/// to get wrong and invisible when wrong would be two chances to get it wrong.
/// It is still **a weak check that catches accident, not malice** -- a torn
/// write, not a forgery -- and a caller that needs the second thing needs a
/// signature instead.
pub(crate) fn checksum(data: &[u8]) -> u16 {
    !folded(sum_of(data))
}

/// Whether `data` already carries a correct sum.
///
/// Summing a block that includes its own correct checksum gives all ones, so
/// this is the form a receiver uses: it needs no knowledge of where in the
/// block the field sits.
pub(super) fn verified(data: &[u8]) -> bool {
    folded(sum_of(data)) == 0xffff
}

/// The unfolded sum of one piece of a block, for a sum taken over several.
///
/// UDP's checksum covers bytes that are not contiguous and not all
/// transmitted, so it has to be accumulated piece by piece. Addition is
/// associative and the fold is left to the end, which makes that sound — with
/// one condition.
///
/// **Every piece but the last must have an even length.** The words are
/// 16-bit, so an odd-length piece ends mid-word, and the next piece's first
/// byte belongs in that word's low half. Summing each piece as though it
/// started a fresh word puts every later byte in the wrong half. Nothing here
/// can detect that, because a piece does not know whether it is last, which is
/// why it is stated here and tested.
pub(super) fn partial(data: &[u8]) -> u32 {
    sum_of(data)
}

/// Fold and complement a sum accumulated from pieces.
pub(super) fn finish(total: u32) -> u16 {
    !folded(total)
}

/// Add `data` as 16-bit big-endian words, widely enough that no carry is lost.
fn sum_of(data: &[u8]) -> u32 {
    let mut total: u32 = 0;
    let mut pairs = data.chunks_exact(2);
    for pair in &mut pairs {
        total += u32::from(u16::from_be_bytes([pair[0], pair[1]]));
    }
    // A final odd byte is the high half of a word whose low half is zero. The
    // zero is not part of the data and is not counted in its length; it exists
    // only so the last byte lands in the half it would have occupied.
    if let [last] = pairs.remainder() {
        total += u32::from(u16::from_be_bytes([*last, 0]));
    }
    total
}

/// Fold the carries out of a wide sum, until there are none left.
///
/// One fold can itself carry: 0xffff + 0xffff is 0x1fffe, which folds to
/// 0xffff, but a sum of 0x1ffff folds to 0x10000 and needs folding again. A
/// single fold is the classic bug here, and it only shows on inputs that carry
/// twice.
fn folded(mut total: u32) -> u16 {
    while total >> 16 != 0 {
        total = (total & 0xffff) + (total >> 16);
    }
    total as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real IPv4 header, with its checksum field zeroed. The sum it should
    /// produce is published alongside it in the usual references, which makes
    /// this a check against the world rather than against this code.
    const header: [u8; 20] = [
        0x45, 0x00, 0x00, 0x73, 0x00, 0x00, 0x40, 0x00, 0x40, 0x11, 0x00, 0x00, 0xc0, 0xa8, 0x00,
        0x01, 0xc0, 0xa8, 0x00, 0xc7,
    ];

    #[test]
    fn a_known_header_produces_its_published_sum() {
        assert_eq!(checksum(&header), 0xb861);
    }

    #[test]
    fn a_header_carrying_its_own_sum_verifies() {
        let mut complete = header;
        let sum = checksum(&header).to_be_bytes();
        complete[10] = sum[0];
        complete[11] = sum[1];
        assert!(verified(&complete));

        // And any single bit flipped in it does not. This is the whole point
        // of the field, so it is checked across the whole header rather than
        // at one convenient byte.
        for index in 0..complete.len() {
            for bit in 0..8 {
                let mut damaged = complete;
                damaged[index] ^= 1 << bit;
                assert!(
                    !verified(&damaged),
                    "a flipped bit at byte {index} bit {bit} still verified"
                );
            }
        }
    }

    #[test]
    fn the_carry_is_folded_back_more_than_once_when_it_has_to_be() {
        // Two words of all ones sum to 0x1fffe, which folds once to 0xffff.
        assert_eq!(folded(0x1fffe), 0xffff);
        // This one folds to 0x10000, whose own carry must be folded again: a
        // single fold leaves 0x0000, and the answer is 0x0001. That one-step
        // difference is the whole bug this loop exists to avoid.
        assert_eq!(folded(0x1ffff), 0x0001);
        assert_eq!(folded(0x2fffe), 0x0001);
        assert_eq!(folded(0x1_0000), 0x0001);
        // Enough words of all ones to carry well past a single fold.
        let many = [0xffu8; 64];
        assert_eq!(checksum(&many), 0x0000);
        // A block verifies when it sums to all ones, which two zero bytes do
        // not: their correct sum is 0xffff, so that is what a block carrying
        // it looks like.
        assert!(verified(&[0xffu8, 0xff]));
        assert!(!verified(&[0x00u8, 0x00]));
    }

    #[test]
    fn an_odd_length_pads_without_lengthening() {
        // The last byte is the high half of its word. Appending the zero the
        // padding implies must not change the answer; appending a zero to an
        // even-length input is a new word and may.
        assert_eq!(checksum(&[0x12]), checksum(&[0x12, 0x00]));
        assert_eq!(
            checksum(&[0x12, 0x34, 0x56]),
            checksum(&[0x12, 0x34, 0x56, 0x00])
        );
        // The pad is not the same as putting the byte in the low half, which
        // is the mistake that looks identical on symmetric data.
        assert_ne!(checksum(&[0x12]), checksum(&[0x00, 0x12]));
    }

    #[test]
    fn nothing_sums_to_all_ones() {
        // An empty block has a zero sum, whose complement is all ones. This is
        // worth pinning because it is the one input where the answer looks
        // like a failure and is not.
        assert_eq!(checksum(&[]), 0xffff);
        assert_eq!(checksum(&[0x00, 0x00]), 0xffff);
    }

    #[test]
    fn a_sum_taken_in_pieces_matches_one_taken_whole() {
        let whole = [0x45u8, 0x00, 0x00, 0x73, 0x00, 0x11, 0xc0, 0xa8];
        assert_eq!(
            finish(partial(&whole[..4]) + partial(&whole[4..])),
            checksum(&whole)
        );
        // Three pieces, all even, in any grouping.
        assert_eq!(
            finish(partial(&whole[..2]) + partial(&whole[2..6]) + partial(&whole[6..])),
            checksum(&whole)
        );
        // A final odd piece is fine, because the pad belongs at the end.
        let odd = [0x45u8, 0x00, 0x00, 0x73, 0x11];
        assert_eq!(
            finish(partial(&odd[..4]) + partial(&odd[4..])),
            checksum(&odd)
        );
    }

    #[test]
    fn splitting_at_an_odd_boundary_gives_a_different_sum() {
        // The condition `partial` states, demonstrated rather than asserted:
        // an odd-length piece that is not last pads mid-block, which puts
        // every later byte in the wrong half of its word. This is why the
        // callers sum the pseudo-header and the datagram, both even until the
        // payload, and never split inside them.
        let whole = [0x45u8, 0x00, 0x00, 0x73, 0x00, 0x11, 0xc0, 0xa8];
        assert_ne!(
            finish(partial(&whole[..3]) + partial(&whole[3..])),
            checksum(&whole)
        );
        assert_ne!(
            finish(partial(&whole[..5]) + partial(&whole[5..])),
            checksum(&whole)
        );
    }

    #[test]
    fn the_sum_does_not_depend_on_where_the_words_sit() {
        // The sum is over words, so swapping whole words leaves it alone while
        // swapping the halves of one word does not. This separates a correct
        // implementation from one that sums bytes.
        let forward = [0x01u8, 0x02, 0x03, 0x04];
        let swapped_words = [0x03u8, 0x04, 0x01, 0x02];
        let swapped_halves = [0x02u8, 0x01, 0x03, 0x04];
        assert_eq!(checksum(&forward), checksum(&swapped_words));
        assert_ne!(checksum(&forward), checksum(&swapped_halves));
    }
}
