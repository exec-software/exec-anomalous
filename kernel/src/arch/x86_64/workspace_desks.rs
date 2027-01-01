//! A private two-desk snapshot for the fixed 1024 × 768 development surface.
//! Validate both compositions before either can become a future launch seed.

pub(super) const seed_size: usize = 36;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct profile([u64; 4]);

fn rectangle_valid(bounds: u64) -> bool {
    let x = bounds & 1023;
    let y = (bounds >> 10) & 1023;
    let width = (bounds >> 20) & 1023;
    let height = (bounds >> 30) & 1023;
    x >= 8 && y >= 56 && width >= 235 && height >= 230 && x + width <= 1016 && y + height <= 712
}

pub(super) fn desk_valid(left: u64, right: u64) -> bool {
    if left >> 58 != 0 || right >> 40 != 0 || !rectangle_valid(left) || !rectangle_valid(right) {
        return false;
    }
    let first = (left >> 40) & 3;
    let second = (left >> 42) & 3;
    let home = (left >> 46) & 1;
    let edge = left >> 48;
    first != second
        && match (left >> 44) & 3 {
            0 => home == 0 && edge == 0,
            1 => (267..=757).contains(&edge),
            2 => (314..=462).contains(&edge),
            _ => edge == 0,
        }
}

impl profile {
    pub(super) fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != seed_size || !bytes.starts_with(b"UDK1") {
            return None;
        }
        let mut words = [0; 4];
        for (word, chunk) in words.iter_mut().zip(bytes[4..].chunks_exact(8)) {
            *word = u64::from_le_bytes(chunk.try_into().ok()?);
        }
        (desk_valid(words[0], words[1]) && desk_valid(words[2], words[3])).then_some(Self(words))
    }

    pub(super) fn encode(self) -> [u8; seed_size] {
        let mut bytes = [0; seed_size];
        bytes[..4].copy_from_slice(b"UDK1");
        for (chunk, word) in bytes[4..].chunks_exact_mut(8).zip(self.0) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }
}

#[derive(Default)]
pub(super) struct desks {
    pub(super) applied: Option<profile>,
    pending: Option<profile>,
}

impl desks {
    pub(super) fn from_seed(applied: Option<profile>) -> Self {
        Self {
            applied,
            pending: None,
        }
    }

    pub(super) fn stage(&mut self, bytes: &[u8], frame_started: bool) -> bool {
        if frame_started
            || self.pending.is_some()
            || bytes.len() != 40 + seed_size
            || bytes[..4] != [40, 0, 4, 0]
            || bytes[4..32] != [0; 28]
            || bytes[32..40] != (seed_size as u64).to_le_bytes()
        {
            return false;
        }
        self.pending = profile::decode(&bytes[40..]);
        self.pending.is_some()
    }

    pub(super) fn presented(&mut self) -> Option<[u64; 4]> {
        let next = self.pending.take()?;
        if self.applied == Some(next) {
            return None;
        }
        self.applied = Some(next);
        Some(next.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(x: u64, y: u64, width: u64, height: u64) -> u64 {
        x | y << 10 | width << 20 | height << 30
    }

    fn pair() -> [u64; 4] {
        let a = bounds(8, 56, 235, 230);
        let b = bounds(781, 482, 235, 230);
        [a | 1 << 42, b, b | 2 << 40 | 3 << 42 | 1 << 47, a]
    }

    #[test]
    fn both_desks_and_all_stage_edges_must_be_canonical() {
        let words = pair();
        for index in 0..4 {
            for bad in [
                bounds(7, 56, 235, 230),
                bounds(8, 55, 235, 230),
                bounds(8, 56, 234, 230),
                bounds(8, 56, 235, 229),
                bounds(8, 56, 1009, 230),
                bounds(8, 56, 235, 657),
            ] {
                let mut changed = words;
                changed[index] = (words[index] & !((1 << 40) - 1)) | bad;
                assert_eq!(profile::decode(&profile(changed).encode()), None);
            }
            let mut changed = words;
            changed[index] |= 1 << if index % 2 == 0 { 58 } else { 40 };
            assert_eq!(profile::decode(&profile(changed).encode()), None);
        }
        assert!(!desk_valid(words[0] | 1 << 40, words[1]));
        for layout in 0..4 {
            for home in 0..2 {
                for edge in 0..1024 {
                    let valid = match layout {
                        0 => home == 0 && edge == 0,
                        1 => edge >= 235 + 32 && 1024 - edge >= 235 + 32,
                        2 => edge >= 64 + 230 + 20 && 712 >= edge + 230 + 20,
                        _ => edge == 0,
                    };
                    assert_eq!(
                        desk_valid(words[0] | layout << 44 | home << 46 | edge << 48, words[1]),
                        valid
                    );
                }
            }
        }
    }

    #[test]
    fn only_the_verified_frame_replaces_the_complete_pair() {
        let original = profile(pair());
        let mut changed = pair();
        changed[3] = bounds(8, 56, 1008, 656);
        let seed = profile(changed).encode();
        assert_eq!(profile::decode(&seed), Some(profile(changed)));
        let mut packet = [0; 40 + seed_size];
        packet[..4].copy_from_slice(&[40, 0, 4, 0]);
        packet[32] = seed_size as u8;
        packet[40..].copy_from_slice(&seed);
        let mut state = desks::from_seed(Some(original));
        for i in 0..44 {
            let mut invalid = packet;
            invalid[i] ^= 1;
            assert!(!state.stage(&invalid, false));
        }
        assert!(!state.stage(&packet[..75], false));
        assert!(!state.stage(&[0; 77], false));
        assert!(!state.stage(&packet, true));
        assert!(state.stage(&packet, false));
        assert!(!state.stage(&packet, false));
        assert_eq!(state.applied, Some(original));
        assert_eq!(state.presented(), Some(changed));
        assert_eq!(state.presented(), None);
        let mut next = desks::from_seed(state.applied);
        assert!(next.stage(&packet, false));
        assert_eq!(next.presented(), None);
        assert_eq!(next.applied, Some(profile(changed)));
    }
}
