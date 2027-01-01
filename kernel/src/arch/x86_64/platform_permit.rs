//! ADR 0404. One exact, bounded QEMU fw_cfg fixture selector.
//! No guest input, DMA selectors, write-mode selectors or payload addresses.

pub(super) fn read<const N: usize>(
    name: &[u8],
    mut select: impl FnMut(u16),
    mut byte: impl FnMut() -> u8,
) -> Option<[u8; N]> {
    if !(1..=64).contains(&N)
        || !(1..=55).contains(&name.len())
        || !name.is_ascii()
        || name.contains(&0)
    {
        return None;
    }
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
                || entry[..4] != (N as u32).to_be_bytes()
                || entry[8 + end..].iter().any(|&b| b != 0)
            {
                return None;
            }
            key = Some(selector);
        }
    }
    select(key?);
    Some(core::array::from_fn(|_| byte()))
}

/// # Safety
/// The BSP owns the QEMU firmware ports exclusively with interrupts masked.
#[cfg(not(test))]
pub(super) unsafe fn item<const N: usize>(name: &[u8]) -> Option<[u8; N]> {
    use core::arch::asm;
    // SAFETY: Only the firmware selectors checked above and serial reads of
    // their data are used. Every loop has a constant upper bound.
    read(
        name,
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

/// # Safety
/// Same exclusive boot-time port claim as `item`.
#[cfg(all(not(test), any(feature = "timebase", feature = "apic_routing")))]
pub(super) unsafe fn matches<const N: usize>(name: &[u8], expected: &[u8; N]) -> bool {
    // SAFETY: The caller owns the firmware selector for the entire scan.
    unsafe { item::<N>(name) }.as_ref() == Some(expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_queries_are_refused_before_port_access() {
        for invalid in [&b""[..], &[0], &[0xff], &[b'a'; 56]] {
            assert!(read::<1>(invalid, |_| panic!(), || panic!()).is_none());
        }
        assert!(read::<0>(b"name", |_| panic!(), || panic!()).is_none());
        assert!(read::<65>(b"name", |_| panic!(), || panic!()).is_none());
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
            assert!(
                read::<13>(
                    b"name",
                    |key| assert!(key < 0x20),
                    || stream.next().unwrap()
                )
                .is_none()
            );
        }
    }
}
