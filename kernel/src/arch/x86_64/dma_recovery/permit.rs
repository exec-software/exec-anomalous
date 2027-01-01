//! One bounded read of the opt-in QEMU fw_cfg item. No DMA selectors.

const name: &[u8] = b"opt/anomalous/dma-recovery";
const empty: &[u8; 13] = b"ich9-empty-v1";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum mode {
    empty,
    disk,
    lost,
}

fn parse(data: &[u8; empty.len()]) -> Option<mode> {
    match data {
        b"ich9-empty-v1" => Some(mode::empty),
        b"ich9-read1-v1" => Some(mode::disk),
        b"ich9-lost1-v1" => Some(mode::lost),
        _ => None,
    }
}

/// # Safety
/// The BSP owns the QEMU firmware ports exclusively with interrupts masked.
#[cfg(not(test))]
pub(super) unsafe fn present() -> Option<mode> {
    // SAFETY: The interrupt-masked BSP owns the selector throughout.
    parse(&unsafe { crate::arch::x86_64::platform_permit::item(name) }?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(entries: &[[u8; 64]], data: &[u8]) -> Option<mode> {
        let mut bytes = b"QEMU"
            .iter()
            .copied()
            .chain(1u32.to_le_bytes())
            .chain((entries.len() as u32).to_be_bytes())
            .chain(entries.iter().flatten().copied())
            .chain(data.iter().copied());
        let mut selectors = [0, 1, 0x19, 0x20].into_iter();
        parse(&crate::arch::x86_64::platform_permit::read(
            name,
            |key| assert_eq!(Some(key), selectors.next()),
            || bytes.next().unwrap(),
        )?)
    }

    #[test]
    fn only_an_exact_unique_read_only_fixture_grants_the_experiment() {
        let mut entry = [0; 64];
        entry[..4].copy_from_slice(&(empty.len() as u32).to_be_bytes());
        entry[5] = 0x20;
        entry[8..8 + name.len()].copy_from_slice(name);
        assert_eq!(fixture(&[entry], empty), Some(mode::empty));
        assert!(fixture(&[entry], b"ich9-empty-v2").is_none());
        assert_eq!(fixture(&[entry], b"ich9-read1-v1"), Some(mode::disk));
        assert_eq!(fixture(&[entry], b"ich9-lost1-v1"), Some(mode::lost));
        let mut other = entry;
        other[8] = b'x';
        assert!(fixture(&[entry, other], empty).is_none());
        assert!(fixture(&[other, entry], empty).is_none());
        other[5] += 1;
        assert_eq!(fixture(&[other, entry], empty), Some(mode::empty));
        other[8] = entry[8];
        assert!(fixture(&[entry, other], empty).is_none());
        assert!(fixture(&[], empty).is_none());
        for i in [3, 4, 5, 6, 8, 63] {
            let mut invalid = entry;
            invalid[i] ^= 0x80;
            if i == 5 {
                invalid[i] = 0x19;
            }
            assert!(fixture(&[invalid], empty).is_none());
        }
    }
}
