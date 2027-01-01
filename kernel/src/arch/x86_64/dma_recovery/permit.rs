//! One bounded read of the opt-in QEMU fw_cfg item. No DMA selectors.

const name: &[u8] = b"opt/anomalous/dma-recovery";
const value: &[u8] = b"ich9-empty-v1";

fn permitted(mut select: impl FnMut(u16), mut byte: impl FnMut() -> u8) -> bool {
    select(0);
    if core::array::from_fn::<_, 4, _>(|_| byte()) != *b"QEMU" {
        return false;
    }
    select(1);
    if u32::from_le_bytes(core::array::from_fn(|_| byte())) & 1 == 0 {
        return false;
    }
    select(0x19);
    let count = u32::from_be_bytes(core::array::from_fn(|_| byte()));
    if !(1..=128).contains(&count) {
        return false;
    }
    let mut key = None;
    let mut seen = [0u16; 128];
    for index in 0..count as usize {
        let entry: [u8; 64] = core::array::from_fn(|_| byte());
        let Some(end) = entry[8..].iter().position(|&b| b == 0) else {
            return false;
        };
        let selector = u16::from_be_bytes([entry[4], entry[5]]);
        if end == 0
            || entry[6..8] != [0, 0]
            || !(0x20..0x4000).contains(&selector)
            || seen[..index].contains(&selector)
        {
            return false;
        }
        seen[index] = selector;
        if &entry[8..8 + end] == name {
            if key.is_some()
                || entry[..4] != (value.len() as u32).to_be_bytes()
                || entry[8 + end..].iter().any(|&b| b != 0)
            {
                return false;
            }
            key = Some(selector);
        }
    }
    let Some(key) = key else {
        return false;
    };
    select(key);
    value.iter().all(|&expected| byte() == expected)
}

/// # Safety
/// The BSP owns the QEMU firmware ports exclusively with interrupts masked.
#[cfg(not(test))]
pub(super) unsafe fn present() -> bool {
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

    fn fixture(entries: &[[u8; 64]], data: &[u8]) -> bool {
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
        entry[..4].copy_from_slice(&(value.len() as u32).to_be_bytes());
        entry[5] = 0x20;
        entry[8..8 + name.len()].copy_from_slice(name);
        assert!(fixture(&[entry], value));
        assert!(!fixture(&[entry], b"ich9-empty-v2"));
        let mut other = entry;
        other[8] = b'x';
        assert!(!fixture(&[entry, other], value));
        assert!(!fixture(&[other, entry], value));
        other[5] += 1;
        assert!(fixture(&[other, entry], value));
        other[8] = entry[8];
        assert!(!fixture(&[entry, other], value));
        assert!(!fixture(&[], value));
        for i in [3, 4, 5, 6, 8, 63] {
            let mut invalid = entry;
            invalid[i] ^= 0x80;
            if i == 5 {
                invalid[i] = 0x19;
            }
            assert!(!fixture(&[invalid], value));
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
            assert!(!permitted(
                |key| assert!(key < 0x20),
                || stream.next().unwrap()
            ));
        }
    }
}
