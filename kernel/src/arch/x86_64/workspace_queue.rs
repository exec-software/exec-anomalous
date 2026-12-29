// Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
// SPDX-License-Identifier: MIT

//! Opt-in Q35 display transport. The guest owns one request, the renderer
//! owns one response. Only the supervisor touches the shared RAM. Nothing
//! here maps an AMD device, uses bus mastering or grants a task access to PCI.

use core::sync::atomic::{AtomicU32, Ordering};

const base: u64 = 0xfe00_0000;
const extent: usize = 4 * 1024 * 1024;
const signature: u32 = u32::from_le_bytes(*b"VRQ1");
const records: usize = 4096;
const output: usize = 32768;
const stride: usize = 1024 * 3;
const rows: usize = 768;
const per_chunk: usize = 334;
const record: usize = 12;
const sdma_tag: u32 = u32::from_le_bytes(*b"SDM1");
const sdma_header: usize = 76;
const sdma_per_chunk: usize = 331;
// The existing display rite admits a 40-byte base plus whole RGB triples.
const _: () =
    assert!((sdma_header - 40).is_multiple_of(3) && sdma_header + sdma_per_chunk * record <= 4056);

// A logical readback role has no relation to a guest or host address.
// Accept only a full-frame COPY_LINEAR to the next alternating slot.
// The host checks the packet again and owns all physical relocation.
fn sdma_request(sequence: u32) -> [u32; 10] {
    let slot = (sequence - 1) & 1;
    [
        sequence,
        slot,
        1,
        0x2f_ffff,
        0,
        0x1000_0000,
        0,
        0x2000_0000 + slot * 0x40_0000,
        0,
        0,
    ]
}
const _: () = assert!(records + (1792 + 24) * record <= output && output + rows * stride <= extent);

// A fixed virtual function in the development machine contract. Never use a
// guest-selected address or infer BAR size by writing the configuration port.
fn matches_device(read: &mut impl FnMut(u32) -> u32) -> bool {
    read(0) == 0x1110_1af4
        && read(4) & 6 == 2
        && read(8) == 0x0500_0001
        && read(12) & 0x00ff_0000 == 0
        && read(44) == 0x1100_1af4
        && read(24) == (base as u32 | 12)
        && read(28) == 0
}

#[cfg(not(test))]
pub(super) fn attach(
    root: &super::address_space,
    framebuffer: super::framebuffer_info,
    vga: bool,
) -> Option<queue<'static>> {
    use core::arch::asm;
    use core::sync::atomic::AtomicBool;
    static claimed: AtomicBool = AtomicBool::new(false);

    // Never let a delayed reply from a withdrawn owner enter a new session.
    if !vga || claimed.swap(true, Ordering::AcqRel) {
        return None;
    }
    let end = framebuffer
        .address
        .checked_add(framebuffer.pitch.checked_mul(framebuffer.height)? as u64)?;
    if framebuffer.address < base + extent as u64 && end > base {
        return None;
    }
    // SAFETY: The sole BSP has IF clear. Select only bus 0, device 8,
    // function 0. Restore the latch and never write configuration data.
    let found = unsafe {
        let before: u32;
        asm!("in eax, dx", in("dx") 0xcf8u16, out("eax") before, options(nostack, preserves_flags));
        let mut read = |offset: u32| {
            let value: u32;
            asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") 0x8000_4000u32 | offset, options(nostack, preserves_flags));
            asm!("in eax, dx", in("dx") 0xcfcu16, out("eax") value, options(nostack, preserves_flags));
            value
        };
        let found = matches_device(&mut read) && matches_device(&mut read);
        asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") before, options(nostack, preserves_flags));
        found
    };
    if !found {
        return None;
    }
    root.validate_borrowed_supervisor_range(base, extent as u64)
        .ok()?;
    // SAFETY: This image is for the fixed Q35 launcher only. The checked
    // function's BAR2 is a sealed 4 MiB RAM object outside the machine's
    // 256 MiB of main memory, mapped for the VM lifetime without hotplug.
    // It is word aligned. Use only atomic accesses to shared storage.
    let words = unsafe { core::slice::from_raw_parts(base as *const AtomicU32, extent / 4) };
    queue::start(words)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct scene {
    ops: usize,
    layers: usize,
    blur: usize,
}

pub(super) struct queue<'a> {
    words: &'a [AtomicU32],
    pub(super) provider: u32,
    pub(super) sdma: bool,
    sequence: u32,
    partial: Option<scene>,
    next: usize,
}

impl<'a> queue<'a> {
    fn start(words: &'a [AtomicU32]) -> Option<Self> {
        if words.len() != extent / 4 || words[0].load(Ordering::Acquire) != signature {
            return None;
        }
        let provider = words[3].load(Ordering::Acquire);
        let link = Self {
            words,
            provider,
            sdma: words[7].load(Ordering::Relaxed) == sdma_tag,
            sequence: 0,
            partial: None,
            next: 0,
        };
        (matches!(provider, 3 | 4)
            && link.live()
            && (!link.sdma || provider == 3)
            && link.words[4..7]
                .iter()
                .chain(&link.words[8..24])
                .all(|w| w.load(Ordering::Acquire) == 0))
        .then_some(link)
    }

    fn live(&self) -> bool {
        self.words[0].load(Ordering::Acquire) == signature
            && self.words[1].load(Ordering::Relaxed) == 1
            && self.words[2].load(Ordering::Relaxed) == extent as u32
            && self.words[3].load(Ordering::Relaxed) == self.provider
            && self.words[7].load(Ordering::Relaxed) == if self.sdma { sdma_tag } else { 0 }
    }

    pub(super) fn assembling(&self) -> bool {
        self.partial.is_some()
    }

    // The incoming bytes are the exact copied body of an admitted display
    // update. Only publish once the final contiguous record has been copied.
    pub(super) fn push(&mut self, bytes: &[u8]) -> Result<bool, &'static str> {
        let (header, limit) = if self.sdma {
            (sdma_header, sdma_per_chunk)
        } else {
            (40, per_chunk)
        };
        if bytes.len() < header || bytes[..4] != [header as u8, 0, 2, 0] || bytes[4..8] != *b"VRQ1"
        {
            return Err("header");
        }
        let field =
            |i| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        let sequence = self.sequence.checked_add(1).ok_or("exhausted")?;
        if self.sdma {
            // Validate every chunk, including the last one used for publication.
            let expected = sdma_request(sequence);
            if field(28) != sequence as usize
                || field(32) != expected[1] as usize
                || bytes[36..40] != *b"SDM1"
                || bytes[72..76] != [0; 4]
                || expected[2..]
                    .iter()
                    .enumerate()
                    .any(|(i, &word)| field(40 + 4 * i) != word as usize)
            {
                return Err("sdma_packet");
            }
        } else if bytes[28..40] != [0; 12] {
            return Err("header");
        }
        let shape = scene {
            ops: field(8),
            layers: field(12),
            blur: field(16),
        };
        let offset = field(20);
        let count = field(24);
        if !(1..=1792).contains(&shape.ops)
            || shape.layers > 24
            || shape.blur > shape.layers
            || offset != self.next
            || self.partial.is_some_and(|previous| previous != shape)
        {
            return Err("order");
        }
        let total = shape.ops + shape.layers;
        if offset >= total
            || count != limit.min(total - offset)
            || bytes.len() != header + count * record
        {
            return Err("length");
        }
        if !self.live()
            || self.words[4].load(Ordering::Acquire) != self.sequence
            || self.words[5].load(Ordering::Acquire) != self.sequence
        {
            return Err("generation");
        }
        let start = (records + offset * record) / 4;
        for (i, word) in bytes[header..].chunks_exact(4).enumerate() {
            self.words[start + i].store(
                u32::from_le_bytes([word[0], word[1], word[2], word[3]]),
                Ordering::Relaxed,
            );
        }
        self.next += count;
        self.partial = Some(shape);
        if self.next != total {
            return Ok(false);
        }
        if self.sdma {
            self.words[12].store(sequence, Ordering::Relaxed);
            self.words[13].store(field(32) as u32, Ordering::Relaxed);
            for (i, dst) in self.words[14..22].iter().enumerate() {
                dst.store(field(40 + 4 * i) as u32, Ordering::Relaxed);
            }
        }
        self.sequence = sequence;
        for (i, value) in [shape.ops, shape.layers, shape.blur, total * record]
            .into_iter()
            .enumerate()
        {
            self.words[8 + i].store(value as u32, Ordering::Relaxed);
        }
        self.words[4].store(self.sequence, Ordering::Release);
        Ok(true)
    }

    // No partial response can reach the display. The caller stages into
    // private RAM and checks the generation again before committing.
    pub(super) fn wait(&self, mut idle: impl FnMut() -> bool) -> Result<(), &'static str> {
        if !self
            .partial
            .is_some_and(|shape| self.next == shape.ops + shape.layers)
        {
            return Err("incomplete");
        }
        // A completion may arrive during the final sleep. Always acquire
        // it once more before declaring timeout, without sleeping again.
        let mut more = true;
        for wakes in 0..=4096 {
            if !self.live() || self.words[4].load(Ordering::Acquire) != self.sequence {
                return Err("withdrawn");
            }
            let done = self.words[5].load(Ordering::Acquire);
            if done == self.sequence {
                if self.words[6].load(Ordering::Relaxed) != 1 {
                    return Err("refused");
                }
                if self.sdma {
                    let expected = sdma_request(self.sequence);
                    if self.words[22].load(Ordering::Relaxed) != self.sequence
                        || self.words[23].load(Ordering::Relaxed) != expected[1] + 1
                        || self.words[12..22]
                            .iter()
                            .zip(expected)
                            .any(|(w, value)| w.load(Ordering::Relaxed) != value)
                    {
                        return Err("sdma_receipt");
                    }
                }
                return Ok(());
            }
            if done.checked_add(1) != Some(self.sequence) {
                return Err("stale");
            }
            if !more || wakes == 4096 {
                break;
            }
            more = idle();
        }
        Err("timeout")
    }

    pub(super) fn row(&self, y: usize, scratch: &mut [u8; 4096]) {
        let start = (output + y * stride) / 4;
        for (dst, src) in scratch[..stride]
            .chunks_exact_mut(4)
            .zip(&self.words[start..start + stride / 4])
        {
            dst.copy_from_slice(&src.load(Ordering::Relaxed).to_le_bytes());
        }
    }

    pub(super) fn finish(&mut self) -> Result<(u32, usize), &'static str> {
        self.wait(|| false)?;
        let chunks = self
            .next
            .div_ceil(if self.sdma { sdma_per_chunk } else { per_chunk });
        self.partial = None;
        self.next = 0;
        Ok((self.sequence, chunks))
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    fn region() -> Vec<AtomicU32> {
        let words: Vec<_> = (0..extent / 4).map(|_| AtomicU32::new(0)).collect();
        for (word, value) in words.iter().zip([signature, 1, extent as u32, 3]) {
            word.store(value, Ordering::Release);
        }
        words
    }

    fn body(ops: usize, layers: usize, offset: usize) -> Vec<u8> {
        let count = per_chunk.min(ops + layers - offset);
        let mut bytes = std::vec![0; 40 + count * record];
        bytes[..4].copy_from_slice(&[40, 0, 2, 0]);
        bytes[4..8].copy_from_slice(b"VRQ1");
        for (i, field) in [ops, layers, layers, offset, count].into_iter().enumerate() {
            bytes[8 + i * 4..12 + i * 4].copy_from_slice(&(field as u32).to_le_bytes());
        }
        bytes[40..].fill(0x5a);
        bytes
    }

    #[test]
    fn requires_fixed_q35_function_without_bus_mastering() {
        let mut fields = [
            0x1110_1af4,
            0x103,
            0x0500_0001,
            0,
            0xfebf_1000,
            0,
            0xfe00_000c,
            0,
            0,
            0,
            0,
            0x1100_1af4,
        ];
        assert!(matches_device(&mut |i| fields[i as usize / 4]));
        for (i, mask) in [
            (0, 1),
            (1, 2),
            (1, 4),
            (2, 1),
            (3, 1 << 16),
            (6, 4),
            (6, 1 << 22),
            (7, 1),
            (11, 1),
        ] {
            fields[i] ^= mask;
            assert!(!matches_device(&mut |i| fields[i as usize / 4]));
            fields[i] ^= mask;
        }
    }

    #[test]
    fn requires_fresh_exact_mapping_and_known_provider() {
        let words = region();
        assert!(queue::start(&words[1..]).is_none());
        for (i, word) in words[..8].iter().enumerate() {
            let old = word.swap(99, Ordering::Relaxed);
            assert!(queue::start(&words).is_none(), "word {i}");
            word.store(old, Ordering::Relaxed);
        }
        words[3].store(4, Ordering::Release);
        assert_eq!(queue::start(&words).unwrap().provider, 4);
    }

    #[test]
    fn rejects_malformed_or_interleaved_chunks_before_publication() {
        let words = region();
        let mut q = queue::start(&words).unwrap();
        let valid = body(335, 0, 0);
        for at in [0, 2, 4, 16, 20, 24, 28, 39] {
            let mut broken = valid.clone();
            broken[at] ^= 1;
            assert!(q.push(&broken).is_err());
        }
        assert!(q.push(&valid[..39]).is_err());
        assert!(q.push(&valid[..valid.len() - 1]).is_err());
        assert!(q.push(&body(0, 0, 0)).is_err());
        assert!(q.push(&body(1793, 0, 0)).is_err());
        assert!(q.push(&body(1, 25, 0)).is_err());
        assert!(!q.assembling());
        assert_eq!(words[records / 4].load(Ordering::Relaxed), 0);
        assert_eq!(q.push(&valid), Ok(false));
        assert!(q.assembling());
        assert_eq!(q.finish(), Err("incomplete"));
        assert!(q.push(&valid).is_err());
        assert!(q.push(&body(336, 0, 334)).is_err());
        assert_eq!(words[4].load(Ordering::Acquire), 0);
        words[5].store(1, Ordering::Release);
        assert_eq!(q.push(&body(335, 0, 334)), Err("generation"));
    }

    #[test]
    fn maximum_scene_publishes_once_and_only_copies_the_selected_row() {
        let words = region();
        let mut q = queue::start(&words).unwrap();
        for offset in (0..1816).step_by(per_chunk) {
            assert_eq!(words[4].load(Ordering::Acquire), 0);
            assert_eq!(
                q.push(&body(1792, 24, offset)),
                Ok(offset + per_chunk >= 1816)
            );
        }
        assert_eq!(words[4].load(Ordering::Acquire), 1);
        let end = (records + 1816 * record) / 4;
        assert_eq!(words[end - 1].load(Ordering::Relaxed), 0x5a5a_5a5a);
        assert_eq!(words[end].load(Ordering::Relaxed), 0);
        words[(output + rows * stride) / 4 - 1].store(0x4433_2211, Ordering::Relaxed);
        words[6].store(1, Ordering::Relaxed);
        words[5].store(1, Ordering::Release);
        assert_eq!(q.wait(|| false), Ok(()));
        let mut scratch = [0xaa; 4096];
        q.row(rows - 1, &mut scratch);
        assert_eq!(
            &scratch[stride - 4..=stride],
            &[0x11, 0x22, 0x33, 0x44, 0xaa]
        );
        assert_eq!(q.finish(), Ok((1, 6)));
        assert!(!q.assembling());
        assert_eq!(q.push(&body(1, 0, 0)), Ok(true));
        assert_eq!(q.wait(|| false), Err("timeout"));
        words[5].store(2, Ordering::Release);
        assert_eq!(q.finish(), Ok((2, 1)));
    }

    #[test]
    fn completion_on_the_last_wake_wins_over_timeout() {
        let words = region();
        let mut q = queue::start(&words).unwrap();
        for (seq, limit) in [(1, 1), (2, 4096)] {
            assert_eq!(q.push(&body(1, 0, 0)), Ok(true));
            let mut wakes = 0;
            assert_eq!(
                q.wait(|| {
                    wakes += 1;
                    if wakes == limit {
                        words[6].store(1, Ordering::Relaxed);
                        words[5].store(seq, Ordering::Release);
                    }
                    limit > 1
                }),
                Ok(())
            );
            assert_eq!(wakes, limit);
            assert_eq!(q.finish(), Ok((seq, 1)));
        }
    }

    #[test]
    fn refusal_timeout_and_late_generation_changes_never_complete() {
        let words = region();
        let mut q = queue::start(&words).unwrap();
        assert_eq!(q.push(&body(1, 0, 0)), Ok(true));
        assert_eq!(q.wait(|| true), Err("timeout"));
        words[5].store(2, Ordering::Release);
        assert_eq!(q.finish(), Err("stale"));
        words[6].store(2, Ordering::Relaxed);
        words[5].store(1, Ordering::Release);
        assert_eq!(q.finish(), Err("refused"));
        words[6].store(1, Ordering::Release);
        assert_eq!(q.wait(|| false), Ok(()));
        words[3].store(4, Ordering::Release);
        assert_eq!(q.finish(), Err("withdrawn"));
        assert!(q.assembling());
    }

    fn sdma_body(sequence: u32, ops: usize, offset: usize) -> Vec<u8> {
        let packet = sdma_request(sequence);
        let count = sdma_per_chunk.min(ops - offset);
        let mut bytes = std::vec![0; 76 + count * record];
        bytes[..8].copy_from_slice(&[76, 0, 2, 0, b'V', b'R', b'Q', b'1']);
        for (i, field) in [(8, ops), (20, offset), (24, count)] {
            bytes[i..i + 4].copy_from_slice(&(field as u32).to_le_bytes());
        }
        bytes[28..32].copy_from_slice(&sequence.to_le_bytes());
        bytes[32..36].copy_from_slice(&packet[1].to_le_bytes());
        bytes[36..40].copy_from_slice(b"SDM1");
        for (dst, word) in bytes[40..72].chunks_exact_mut(4).zip(&packet[2..]) {
            dst.copy_from_slice(&word.to_le_bytes());
        }
        bytes[76..].fill(0x3e);
        bytes
    }

    #[test]
    fn sdma_requires_a_fresh_radeon_peer_and_exact_logical_packet() {
        let words = region();
        let mut ordinary = queue::start(&words).unwrap();
        assert!(ordinary.push(&sdma_body(1, 1, 0)).is_err());
        words[7].store(sdma_tag, Ordering::Release);
        words[3].store(4, Ordering::Release);
        assert!(queue::start(&words).is_none());
        words[3].store(3, Ordering::Release);
        for word in &words[8..24] {
            word.store(1, Ordering::Release);
            assert!(queue::start(&words).is_none());
            word.store(0, Ordering::Release);
        }
        let mut q = queue::start(&words).unwrap();
        assert!(q.push(&body(1, 0, 0)).is_err());
        let valid = sdma_body(1, 332, 0);
        for offset in 28..76 {
            let mut invalid = valid.clone();
            invalid[offset] ^= 1;
            assert_eq!(q.push(&invalid), Err("sdma_packet"));
            assert!(!q.assembling());
        }
        assert_eq!(q.push(&valid), Ok(false));
        let mut wrong = sdma_body(1, 332, 331);
        wrong[60] ^= 1;
        assert_eq!(q.push(&wrong), Err("sdma_packet"));
        assert_eq!(words[4].load(Ordering::Acquire), 0);
        assert_eq!(words[12].load(Ordering::Acquire), 0);
    }

    #[test]
    fn sdma_alternates_only_after_a_matching_receipt_and_rechecks_after_staging() {
        let words = region();
        words[7].store(sdma_tag, Ordering::Release);
        let mut q = queue::start(&words).unwrap();
        for sequence in 1..=4 {
            for offset in (0..1792).step_by(sdma_per_chunk) {
                assert_eq!(
                    q.push(&sdma_body(sequence, 1792, offset)),
                    Ok(offset == 1655)
                );
            }
            assert_eq!(words[4].load(Ordering::Acquire), sequence);
            let slot = (sequence - 1) & 1;
            assert_eq!(words[13].load(Ordering::Relaxed), slot);
            assert_eq!(
                words[19].load(Ordering::Relaxed),
                0x2000_0000 + slot * 0x0040_0000
            );
            assert_eq!(words[records / 4].load(Ordering::Relaxed), 0x3e3e_3e3e);
            words[6].store(1, Ordering::Relaxed);
            words[5].store(sequence, Ordering::Release);
            assert_eq!(q.wait(|| false), Err("sdma_receipt"));
            words[22].store(sequence, Ordering::Relaxed);
            words[23].store(slot + 1, Ordering::Relaxed);
            assert_eq!(q.wait(|| false), Ok(()));
            for word in &words[12..24] {
                word.fetch_xor(1, Ordering::Relaxed);
                assert_eq!(q.finish(), Err("sdma_receipt"));
                word.fetch_xor(1, Ordering::Relaxed);
            }
            assert_eq!(q.finish(), Ok((sequence, 6)));
            assert_eq!(q.push(&sdma_body(sequence, 1, 0)), Err("sdma_packet"));
        }
        q.sequence = u32::MAX;
        assert_eq!(q.push(&sdma_body(1, 1, 0)), Err("exhausted"));
    }
}
