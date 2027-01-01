//! Application-scoped Reactor bookmarks. A display preface replaces one slot,
//! but only a verified presentation may publish the resulting whole library.

use super::workspace_desks::desk_valid;
use core::fmt;

pub(super) const seed_size: usize = 196;
const child_slots: usize = 4;
type slot = [u64; 4];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct profile([slot; 6]);

// Two banks of ten six-bit tokens. Each bank's upper nibble is reserved.
// The command palette's literal-key escape (28) has no meaning in a name.
fn name_valid(banks: [u64; 2]) -> bool {
    let mut after_space = true;
    let mut ended = false;
    for mut bank in banks {
        for _ in 0..10 {
            match bank & 63 {
                0 => ended = true,
                1..=26 | 29..=38 if !ended => after_space = false,
                27 if !ended && !after_space => after_space = true,
                _ => return false,
            }
            bank >>= 6;
        }
        if bank != 0 {
            return false;
        }
    }
    !after_space
}

fn read_words(words: &mut [u64], bytes: &[u8]) {
    for (word, chunk) in words.iter_mut().zip(bytes.as_chunks::<8>().0) {
        *word = u64::from_le_bytes(*chunk);
    }
}

impl profile {
    fn replace(&mut self, index: usize, entry: slot) {
        self.0[index] = entry;
        // The second slot cannot survive on its own. Removing the first
        // compacts that application only, as part of the same frame edit.
        if index < child_slots && index.is_multiple_of(2) && entry == [0; 4] {
            self.0.swap(index, index + 1);
        }
    }

    fn valid(&self) -> bool {
        // Two child slots per application, then two independent project
        // roots. The root role has a separate name scope from its children.
        for [first, second] in self.0[..child_slots].as_chunks::<2>().0 {
            if second != &[0; 4] && (first == &[0; 4] || first[2..] == second[2..]) {
                return false;
            }
        }
        for &[left, right, name, tail] in &self.0 {
            if [left, right, name, tail] != [0; 4]
                && (!desk_valid(left, right) || !name_valid([name, tail]))
            {
                return false;
            }
        }
        true
    }

    pub(super) fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != seed_size || !bytes.starts_with(b"UVW1") {
            return None;
        }
        let mut result = Self::default();
        read_words(result.0.as_flattened_mut(), &bytes[4..]);
        result.valid().then_some(result)
    }

    pub(super) fn encode(&self) -> [u8; seed_size] {
        let mut bytes = [0; seed_size];
        bytes[..4].copy_from_slice(b"UVW1");
        for (chunk, word) in bytes[4..].chunks_exact_mut(8).zip(self.0.as_flattened()) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }
}

impl fmt::Display for profile {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut separator = "[";
        for word in self.0.as_flattened() {
            write!(output, "{separator}{word}")?;
            separator = ",";
        }
        output.write_str("]")
    }
}

pub(super) struct views {
    pub(super) applied: profile,
    pending: Option<(usize, slot)>,
}

impl views {
    pub(super) fn from_seed(applied: profile) -> Self {
        Self {
            applied,
            pending: None,
        }
    }

    pub(super) fn stage(&mut self, bytes: &[u8], frame_started: bool) -> bool {
        if frame_started
            || self.pending.is_some()
            || bytes.len() != 82
            || bytes[..4] != [40, 0, 5, 0]
            || bytes[4..32] != [0; 28]
            || bytes[32..40] != 42_u64.to_le_bytes()
            || bytes[40..44] != *b"UVS1"
            || bytes[45..48] != [0; 3]
            // Display bodies occupy whole RGB8 triples even for metadata.
            || bytes[80..82] != [0; 2]
        {
            return false;
        }
        let index = usize::from(bytes[44]);
        if index >= self.applied.0.len() {
            return false;
        }
        let mut entry = [0; 4];
        read_words(&mut entry, &bytes[48..80]);
        let mut next = self.applied;
        next.replace(index, entry);
        if !next.valid() {
            return false;
        }
        self.pending = Some((index, entry));
        true
    }

    pub(super) fn presented(&mut self) -> Option<&profile> {
        let (index, entry) = self.pending.take()?;
        if self.applied.0[index] == entry {
            return None;
        }
        self.applied.replace(index, entry);
        Some(&self.applied)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    fn saved(name: u64) -> slot {
        let a = 8 | 56 << 10 | 235 << 20 | 230 << 30;
        let b = 781 | 482 << 10 | 235 << 20 | 230 << 30;
        [a | 1 << 42, b, name, 0]
    }

    fn patch(index: u32, entry: slot) -> [u8; 82] {
        let mut bytes = [0; 82];
        bytes[..4].copy_from_slice(&[40, 0, 5, 0]);
        bytes[32] = 42;
        bytes[40..44].copy_from_slice(b"UVS1");
        bytes[44..48].copy_from_slice(&index.to_le_bytes());
        for (chunk, word) in bytes[48..80].chunks_exact_mut(8).zip(entry) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn names_use_only_contiguous_letters_digits_and_internal_single_spaces() {
        for token in 0..64 {
            let letter = matches!(token, 1..=26 | 29..=38);
            assert_eq!(name_valid([token, 0]), letter);
            assert_eq!(
                name_valid([1 | token << 6 | 2 << 12, 0]),
                letter || token == 27
            );
        }
        let ten = (0..10).fold(0, |word, _| word << 6 | 1);
        let gap = (ten & ((1 << 54) - 1)) | 27 << 54;
        assert!(name_valid([ten, ten]));
        assert!(name_valid([gap, 38]));
        assert!(name_valid([ten, 27 | 38 << 6]));
        assert!(!name_valid([gap, 27 | 38 << 6]));
        assert!(!name_valid([gap, 0]));
        assert!(!name_valid([ten, gap]));
        assert!(!name_valid([1, 1]));
        for bit in 60..64 {
            assert!(!name_valid([ten | 1 << bit, 0]));
            assert!(!name_valid([ten, ten | 1 << bit]));
        }
    }

    #[test]
    fn seed_is_exact_and_all_slots_share_desk_validation() {
        let empty = profile::default();
        assert_eq!(profile::decode(&empty.encode()), Some(empty));
        assert_eq!(
            std::format!("{empty}"),
            "[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]"
        );
        let full = profile([saved(1), saved(2), saved(1), saved(3), saved(1), saved(1)]);
        let bytes = full.encode();
        assert_eq!(&bytes[..4], b"UVW1");
        assert_eq!(&bytes[4..12], &saved(1)[0].to_le_bytes());
        assert_eq!(&bytes[116..124], &3_u64.to_le_bytes());
        assert_eq!(profile::decode(&bytes), Some(full));
        assert_eq!(profile::decode(&bytes[..195]), None);
        let mut long = [0; 197];
        long[..196].copy_from_slice(&bytes);
        assert_eq!(profile::decode(&long), None);
        for index in 0..4 {
            let mut wrong = bytes;
            wrong[index] ^= 1;
            assert_eq!(profile::decode(&wrong), None);
        }
        for index in 0..6 {
            for part in 0..4 {
                let mut bad = full;
                bad.0[index][part] |= 1 << 63;
                assert_eq!(profile::decode(&bad.encode()), None);
            }
            for part in 0..3 {
                let mut bad = full;
                bad.0[index][part] = 0;
                assert_eq!(profile::decode(&bad.encode()), None);
            }
        }
        for base in [0, 2] {
            let mut bad = full;
            bad.0[base] = [0; 4];
            assert_eq!(profile::decode(&bad.encode()), None);
            bad.0[base] = bad.0[base + 1];
            assert_eq!(profile::decode(&bad.encode()), None);
        }
    }

    #[test]
    fn only_one_canonical_edit_may_precede_a_frame() {
        let mut session = views::from_seed(profile::default());
        let edit = patch(0, saved(1));
        assert_eq!((edit.len() - 40) % 3, 0);
        for index in (0..48).chain(80..82) {
            let mut invalid = edit;
            invalid[index] ^= 0x80;
            assert!(!session.stage(&invalid, false));
        }
        assert!(!session.stage(&edit[..80], false));
        assert!(!session.stage(&edit[..81], false));
        assert!(!session.stage(&[0; 83], false));
        assert!(!session.stage(&patch(6, saved(1)), false));
        assert!(!session.stage(&patch(0, saved(28)), false));
        assert!(!session.stage(&patch(1, saved(1)), false));
        assert!(!session.stage(&edit, true));
        assert_eq!(session.presented(), None);
        assert!(session.stage(&edit, false));
        assert!(!session.stage(&patch(2, saved(1)), false));
        assert_eq!(session.applied, profile::default());
        let expected = profile([saved(1), [0; 4], [0; 4], [0; 4], [0; 4], [0; 4]]);
        assert_eq!(session.presented(), Some(&expected));
        assert_eq!(session.presented(), None);
        assert!(session.stage(&edit, false));
        assert_eq!(session.presented(), None);
        assert!(!session.stage(&patch(1, saved(1)), false));
        assert_eq!(session.applied, expected);
    }

    #[test]
    fn deletion_compacts_only_the_edited_application_after_presentation() {
        let full = profile([saved(1), saved(2), saved(1), saved(3), saved(1), saved(1)]);
        for base in [0, 2] {
            let mut session = views::from_seed(full);
            assert!(session.stage(&patch(base, [0; 4]), false));
            assert_eq!(session.applied, full);
            let mut expected = full;
            let i = base as usize;
            expected.0[i] = full.0[i + 1];
            expected.0[i + 1] = [0; 4];
            assert_eq!(session.presented(), Some(&expected));
            assert_eq!(profile::decode(&session.applied.encode()), Some(expected));
            assert!(session.stage(&patch(base, [0; 4]), false));
            expected.0[i] = [0; 4];
            assert_eq!(session.presented(), Some(&expected));
            assert!(session.stage(&patch(base, [0; 4]), false));
            assert_eq!(session.presented(), None);
            let mut other = views::from_seed(full);
            assert!(other.stage(&patch(base + 1, [0; 4]), false));
            expected.0[i] = full.0[i];
            assert_eq!(other.presented(), Some(&expected));
        }
    }

    #[test]
    fn project_roots_have_independent_positions_and_name_scopes() {
        let mut session = views::from_seed(profile::default());
        let mut expected = profile::default();
        for slot in [5, 4, 0, 2] {
            assert!(session.stage(&patch(slot, saved(1)), false));
            expected.0[slot as usize] = saved(1);
            assert_eq!(session.presented(), Some(&expected));
            assert_eq!(profile::decode(&expected.encode()), Some(expected));
        }
        assert!(session.stage(&patch(4, [0; 4]), false));
        expected.0[4] = [0; 4];
        assert_eq!(session.presented(), Some(&expected));
        assert_eq!(profile::decode(&expected.encode()), Some(expected));
    }
}
