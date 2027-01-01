//! Private Uniscreen display metadata. Only the next verified frame promotes
//! a candidate. No profile grants a file, a renderer or another capability.

#[derive(Default)]
pub(super) struct canvas {
    pub(super) applied: u32,
    pending: Option<u32>,
}

fn valid(word: u32) -> bool {
    word >> 16 == 0x4341 && word & 1 == 0 && word & 0x3000 != 0x3000 && word & 0xc00 != 0xc00
}

impl canvas {
    pub(super) fn from_seed(word: u32) -> Self {
        Self {
            applied: if valid(word) { word } else { 0 },
            pending: None,
        }
    }

    pub(super) fn stage(&mut self, bytes: &[u8], frame_started: bool) -> bool {
        if frame_started
            || self.pending.is_some()
            || bytes.len() != 49
            || bytes[..4] != [40, 0, 3, 0]
            || bytes[4..32] != [0; 28]
            || bytes[32..40] != 9_u64.to_le_bytes()
            || bytes[40..44] != *b"UCAP"
            || bytes[48] != 0
        {
            return false;
        }
        let word = u32::from_le_bytes([bytes[44], bytes[45], bytes[46], bytes[47]]);
        if !valid(word) {
            return false;
        }
        self.pending = Some(word);
        true
    }

    pub(super) fn presented(&mut self) -> Option<u32> {
        let next = self.pending.take()?;
        if next == self.applied {
            return None;
        }
        self.applied = next;
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(word: u32) -> [u8; 49] {
        let mut bytes = [0; 49];
        bytes[..4].copy_from_slice(&[40, 0, 3, 0]);
        bytes[32] = 9;
        bytes[40..44].copy_from_slice(b"UCAP");
        bytes[44..48].copy_from_slice(&word.to_le_bytes());
        bytes
    }

    #[test]
    fn only_one_complete_frame_can_publish_a_change() {
        let seed = 0x4341_1000;
        let tide = 0x4341_ebfe;
        let mut session = canvas::from_seed(seed);
        assert_eq!(session.presented(), None);
        assert!(!session.stage(&patch(tide), true));
        assert!(session.stage(&patch(tide), false));
        assert!(!session.stage(&patch(seed), false));
        assert_eq!(session.applied, seed);
        assert_eq!(session.presented(), Some(tide));
        assert_eq!(session.presented(), None);
        assert!(session.stage(&patch(tide), false));
        assert_eq!(session.presented(), None);
        assert!(session.stage(&patch(seed), false));
        let mut relaunch = canvas::from_seed(session.applied);
        assert_eq!(relaunch.presented(), None);
        assert_eq!(relaunch.applied, tide);
    }

    #[test]
    fn seed_and_preface_require_canonical_words_and_exact_framing() {
        let mut session = canvas::default();
        for word in [0, 0x4342_0000, 0x4341_0001, 0x4341_3000, 0x4341_0c00] {
            assert_eq!(canvas::from_seed(word).applied, 0);
            assert!(!session.stage(&patch(word), false));
        }
        let bytes = patch(0x4341_0000);
        for index in (0..44).chain([48]) {
            let mut changed = bytes;
            changed[index] ^= 1;
            assert!(!session.stage(&changed, false));
        }
        assert!(!session.stage(&bytes[..48], false));
        assert!(!session.stage(&[0; 50], false));
        assert_eq!(session.presented(), None);
    }
}
