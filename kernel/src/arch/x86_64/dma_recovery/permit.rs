//! One bounded read of the opt-in QEMU fw_cfg item. No DMA selectors.

const name: &[u8] = b"opt/anomalous/dma-recovery";
const empty: &[u8; 13] = b"ich9-empty-v1";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum mode {
    empty,
    disk,
    lost,
}

fn permitted(mut select: impl FnMut(u16), mut byte: impl FnMut() -> u8) -> Option<mode> {
    select(0);
    if core::array::from_fn::<_, 4, _>(|_| byte()) != *b"QEMU" {
        return None;
    }
    select(1);
    if u32::from_le_bytes(core::array::from_fn(|_| byte())) & 1 == 0 {
        return None;
    }
    select(0x19);
    let count = u32::from_be_bytes(core::array::from_fn(|_| byte()));
    if !(1..=128).contains(&count) {
        return None;
    }
    let mut key = None;
    let mut seen = [0u16; 128];
    for index in 0..count as usize {
        let entry: [u8; 64] = core::array::from_fn(|_| byte());
        let end = entry[8..].iter().position(|&b| b == 0)?;
        let selector = u16::from_be_bytes([entry[4], entry[5]]);
        if end == 0
            || entry[6..8] != [0, 0]
            || !(0x20..0x4000).contains(&selector)
            || seen[..index].contains(&selector)
        {
            return None;
        }
        seen[index] = selector;
        if &entry[8..8 + end] == name {
            if key.is_some()
                || entry[..4] != (empty.len() as u32).to_be_bytes()
                || entry[8 + end..].iter().any(|&b| b != 0)
            {
                return None;
            }
            key = Some(selector);
        }
    }
    select(key?);
    match &core::array::from_fn::<_, { empty.len() }, _>(|_| byte()) {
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
    use core::arch::asm;
    // SAFETY: Only the firmware selectors checked above and serial reads of
    // their data are used. Every loop has a constant upper bound.
    permitted(
        |selector| unsafe {
            asm!("out dx, ax", in("dx") 0x510u16, in("ax") selector, options(nostack, preserves_flags));
        },
        || unsafe {
            let b: u8;
            asm!("in al, dx", in("dx") 0x511u16, out("al") b, options(nostack, preserves_flags));
            b
        },
    )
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
        permitted(
            |key| assert_eq!(Some(key), selectors.next()),
            || bytes.next().unwrap(),
        )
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

    #[test]
    fn unsupported_firmware_and_unbounded_directories_are_refused_before_payload() {
        for (signature, revision, count) in
            [(*b"none", 1u32, 1u32), (*b"QEMU", 0, 1), (*b"QEMU", 1, 129)]
        {
            let mut stream = signature
                .into_iter()
                .chain(revision.to_le_bytes())
                .chain(count.to_be_bytes());
            assert!(permitted(|key| assert!(key < 0x20), || stream.next().unwrap()).is_none());
        }
    }
}
