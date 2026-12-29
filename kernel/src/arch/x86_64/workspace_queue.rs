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
const output_end: usize = output + crate::display::rgb8_frame_byte_length;
const per_chunk: usize = 334;
const record: usize = 12;
const sdma_tag: u32 = u32::from_le_bytes(*b"SDM1");
const sdma_header: usize = 76;
const sdma_per_chunk: usize = 331;
const sdma_va_tag: u32 = u32::from_le_bytes(*b"SDM2");
const sdma_va_header: usize = 124;
const sdma_va_per_chunk: usize = 327;
// The existing display rite admits a 40-byte base plus whole RGB triples.
const _: () = {
    assert!((sdma_header - 40).is_multiple_of(3) && sdma_header + sdma_per_chunk * record <= 4056);
    assert!(
        (sdma_va_header - 40).is_multiple_of(3)
            && sdma_va_header + sdma_va_per_chunk * record <= 4056
    );
};

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum sdma_mode {
    logical = sdma_tag,
    guarded = sdma_va_tag,
}

struct sdma_request {
    packet: [u32; 10],
    bindings: Option<[u32; 12]>,
}

impl sdma_mode {
    // These are GPU virtual addresses in a fixed reservation. No value
    // supplied by the workspace or renderer is ever used as a CPU pointer.
    pub(super) fn command_page(self, slot: u32) -> Option<u64> {
        (self == Self::guarded).then(|| 0x2_0090_4000 + u64::from(slot) * 0x2000)
    }

    fn request(self, sequence: u32) -> sdma_request {
        let slot = (sequence - 1) & 1;
        let bytes = 0x30_0000;
        let (src, dst, high, bindings) = if let Some(ib) = self.command_page(slot) {
            // Exact source, destination and command page for this slot.
            // The single active destination grants write access only.
            let src = 0x1000;
            let dst = 0x30_2000 + slot * 0x30_1000;
            let high = 2;
            let bindings = [
                src,
                high,
                bytes,
                1,
                dst,
                high,
                bytes,
                2,
                ib as u32,
                (ib >> 32) as u32,
                4096,
                1,
            ];
            (src, dst, high, Some(bindings))
        } else {
            // In SDM1 the host relocates logical roles itself.
            (0x1000_0000, 0x2000_0000 + slot * 0x40_0000, 0, None)
        };
        sdma_request {
            packet: [sequence, slot, 1, bytes - 1, 0, src, high, dst, high, 0],
            bindings,
        }
    }
}

const _: () = assert!(records + (1792 + 24) * record <= output && output_end <= extent);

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
    pub(super) sdma: Option<sdma_mode>,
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
        let sdma = match (provider, words[7].load(Ordering::Relaxed)) {
            (3 | 4, 0) => None,
            (3, sdma_tag) => Some(sdma_mode::logical),
            (3, sdma_va_tag) => Some(sdma_mode::guarded),
            _ => return None,
        };
        let control_words = if sdma == Some(sdma_mode::guarded) {
            38
        } else {
            24
        };
        let link = Self {
            words,
            provider,
            sdma,
            sequence: 0,
            partial: None,
            next: 0,
        };
        (link.live()
            && link.words[4..7]
                .iter()
                .chain(&link.words[8..control_words])
                .all(|w| w.load(Ordering::Acquire) == 0))
        .then_some(link)
    }

    fn live(&self) -> bool {
        self.words[0].load(Ordering::Acquire) == signature
            && self.words[1].load(Ordering::Relaxed) == 1
            && self.words[2].load(Ordering::Relaxed) == extent as u32
            && self.words[3].load(Ordering::Relaxed) == self.provider
            && self.words[7].load(Ordering::Relaxed) == self.sdma.map_or(0, |mode| mode as u32)
    }

    pub(super) fn selector(&self) -> u32 {
        match self.sdma {
            None => self.provider,
            Some(sdma_mode::logical) => 5,
            Some(sdma_mode::guarded) => 6,
        }
    }

    fn layout(&self) -> (usize, usize) {
        match self.sdma {
            None => (40, per_chunk),
            Some(sdma_mode::logical) => (sdma_header, sdma_per_chunk),
            Some(sdma_mode::guarded) => (sdma_va_header, sdma_va_per_chunk),
        }
    }

    pub(super) fn assembling(&self) -> bool {
        self.partial.is_some()
    }

    // The incoming bytes are the exact copied body of an admitted display
    // update. Only publish once the final contiguous record has been copied.
    pub(super) fn push(&mut self, bytes: &[u8]) -> Result<bool, &'static str> {
        let (header, limit) = self.layout();
        if bytes.len() < header || bytes[..4] != [header as u8, 0, 2, 0] || bytes[4..8] != *b"VRQ1"
        {
            return Err("header");
        }
        let field =
            |i| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        let sequence = self.sequence.checked_add(1).ok_or("exhausted")?;
        if let Some(mode) = self.sdma {
            // Validate every chunk, including the last one used for publication.
            let expected = mode.request(sequence);
            if field(28) != sequence as usize
                || field(32) != expected.packet[1] as usize
                || field(36) != mode as usize
                || field(header - 4) != 0
                || expected.packet[2..]
                    .iter()
                    .chain(expected.bindings.iter().flatten())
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
        if let Some(mode) = self.sdma {
            self.words[12].store(sequence, Ordering::Relaxed);
            self.words[13].store(field(32) as u32, Ordering::Relaxed);
            for (i, dst) in self.words[14..22].iter().enumerate() {
                dst.store(field(40 + 4 * i) as u32, Ordering::Relaxed);
            }
            // Leave the renderer-owned receipt at words 22 and 23 intact.
            if mode == sdma_mode::guarded {
                for (i, dst) in self.words[24..36].iter().enumerate() {
                    dst.store(field(72 + 4 * i) as u32, Ordering::Relaxed);
                }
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

    // Keep acquisition, the private snapshot and receipt revalidation in
    // order. On failure the caller discards any staged frame before replay.
    pub(super) fn receive(
        &mut self,
        stage: &mut crate::display::rgb8_frame_stage<'_>,
        idle: impl FnMut() -> bool,
    ) -> Result<(u32, usize), &'static str> {
        self.wait(idle)?;
        self.stage_frame(stage)?;
        self.finish()
    }

    fn wait(&self, mut idle: impl FnMut() -> bool) -> Result<(), &'static str> {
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
                if let Some(mode) = self.sdma {
                    let expected = mode.request(self.sequence);
                    let matches = |start: usize, values: &[u32]| {
                        self.words[start..start + values.len()]
                            .iter()
                            .zip(values)
                            .all(|(w, &value)| w.load(Ordering::Relaxed) == value)
                    };
                    if !matches(12, &expected.packet)
                        || !matches(22, &[self.sequence, expected.packet[1] + 1])
                    {
                        return Err("sdma_receipt");
                    }
                    if let Some(bindings) = expected.bindings {
                        // Compare the echoed IB with the private expectation,
                        // never with an address read from shared memory.
                        if !matches(24, &bindings) || !matches(36, &bindings[8..10]) {
                            return Err("sdma_receipt");
                        }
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

    fn stage_frame(
        &self,
        stage: &mut crate::display::rgb8_frame_stage<'_>,
    ) -> Result<(), &'static str> {
        stage
            .stage_queue_frame(&self.words[output / 4..output_end / 4])
            .map_err(|_| "workspace_queue_frame")
    }

    fn finish(&mut self) -> Result<(u32, usize), &'static str> {
        // Keep the relaxed payload loads before the second receipt check.
        core::sync::atomic::fence(Ordering::Acquire);
        self.wait(|| false)?;
        let chunks = self.next.div_ceil(self.layout().1);
        self.partial = None;
        self.next = 0;
        Ok((self.sequence, chunks))
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::display::{rgb8_frame_byte_length, rgb8_frame_row_bytes, rgb8_frame_stage};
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
        assert_eq!(queue::start(&words).unwrap().selector(), 4);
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
    fn maximum_scene_publishes_once_and_stages_only_the_rgb_payload() {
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
        let first = output / 4;
        let last = output_end / 4 - 1;
        words[first - 1].store(u32::MAX, Ordering::Relaxed);
        words[first].store(0x0403_0201, Ordering::Relaxed);
        words[first + rgb8_frame_row_bytes / 4].store(0x0807_0605, Ordering::Relaxed);
        words[last].store(0x4433_2211, Ordering::Relaxed);
        words[last + 1].store(u32::MAX, Ordering::Relaxed);
        words[6].store(1, Ordering::Relaxed);
        words[5].store(1, Ordering::Release);
        let mut pixels = std::vec![0; rgb8_frame_byte_length];
        let mut stage = rgb8_frame_stage::try_new(&mut pixels).unwrap();
        assert_eq!(q.receive(&mut stage, || false), Ok((1, 6)));
        assert!(stage.is_complete());
        assert_eq!(&pixels[..4], &[1, 2, 3, 4]);
        assert_eq!(&pixels[rgb8_frame_row_bytes..][..4], &[5, 6, 7, 8]);
        assert_eq!(&pixels[pixels.len() - 4..], &[0x11, 0x22, 0x33, 0x44]);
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
        let packet = sdma_mode::logical.request(sequence).packet;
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

    // Build the wire fixture independently of the supervisor's ranges.
    fn guarded_body(sequence: u32, ops: usize, layers: usize, offset: usize) -> Vec<u8> {
        let slot = (sequence - 1) & 1;
        let (dst, ib) = [(0x302000, 0x904000), (0x603000, 0x906000)][slot as usize];
        let count = 327.min(ops + layers - offset);
        let mut bytes = std::vec![0; 124 + count * 12];
        bytes[..8].copy_from_slice(&[124, 0, 2, 0, b'V', b'R', b'Q', b'1']);
        for (at, field) in [(8, ops), (12, layers), (20, offset), (24, count)] {
            bytes[at..at + 4].copy_from_slice(&(field as u32).to_le_bytes());
        }
        bytes[28..32].copy_from_slice(&sequence.to_le_bytes());
        bytes[32..36].copy_from_slice(&slot.to_le_bytes());
        bytes[36..40].copy_from_slice(b"SDM2");
        let packet: [u32; 8] = [1, 0x2fffff, 0, 0x1000, 2, dst, 2, 0];
        let mappings = [
            [0x1000, 2, 0x300000, 1],
            [dst, 2, 0x300000, 2],
            [ib, 2, 4096, 1],
        ];
        for (out, word) in bytes[40..120]
            .chunks_exact_mut(4)
            .zip(packet.into_iter().chain(mappings.into_iter().flatten()))
        {
            out.copy_from_slice(&word.to_le_bytes());
        }
        bytes[124..].fill(0xb4);
        bytes
    }

    #[test]
    fn guarded_requires_a_fresh_radeon_peer_and_rejects_mixed_formats() {
        let words = region();
        let guarded = guarded_body(1, 1, 0, 0);
        let mut ordinary = queue::start(&words).unwrap();
        assert_eq!(ordinary.selector(), 3);
        assert_eq!(ordinary.push(&guarded), Err("header"));
        words[7].store(sdma_tag, Ordering::Release);
        let mut logical = queue::start(&words).unwrap();
        assert_eq!(logical.selector(), 5);
        assert_eq!(logical.push(&guarded), Err("header"));
        words[7].store(sdma_va_tag, Ordering::Release);
        words[3].store(4, Ordering::Release);
        assert!(queue::start(&words).is_none());
        words[3].store(3, Ordering::Release);
        for word in &words[8..38] {
            word.store(1, Ordering::Release);
            assert!(queue::start(&words).is_none());
            word.store(0, Ordering::Release);
        }
        let mut q = queue::start(&words).unwrap();
        assert_eq!((q.provider, q.selector()), (3, 6));
        assert_eq!(q.push(&body(1, 0, 0)), Err("header"));
        assert_eq!(q.push(&sdma_body(1, 1, 0)), Err("header"));
        words[7].store(sdma_tag, Ordering::Release);
        assert_eq!(q.push(&guarded), Err("generation"));
        assert_eq!(words[4].load(Ordering::Acquire), 0);
    }

    #[test]
    fn guarded_checks_every_chunk_before_publishing_any_bindings() {
        let words = region();
        words[7].store(sdma_va_tag, Ordering::Release);
        let mut q = queue::start(&words).unwrap();
        for offset in [0, 327] {
            let valid = guarded_body(1, 328, 0, offset);
            assert_eq!(valid.len(), if offset == 0 { 4048 } else { 136 });
            assert!((valid.len() - 40).is_multiple_of(3));
            assert_eq!(q.push(&valid[..123]), Err("header"));
            assert_eq!(q.push(&valid[..valid.len() - 1]), Err("length"));
            for at in 28..124 {
                let mut bad = valid.clone();
                bad[at] ^= 1;
                assert_eq!(q.push(&bad), Err("sdma_packet"), "chunk {offset} byte {at}");
            }
            assert_eq!(words[4].load(Ordering::Acquire), 0);
            assert!(words[12..38].iter().all(|w| w.load(Ordering::Relaxed) == 0));
            assert_eq!(q.push(&valid), Ok(offset == 327));
        }
        assert_eq!(words[4].load(Ordering::Acquire), 1);
        assert_eq!(words[records / 4].load(Ordering::Relaxed), 0xb4b4_b4b4);
        assert_eq!(
            words[(records + 328 * record) / 4].load(Ordering::Relaxed),
            0
        );
    }

    #[test]
    fn changed_command_page_discards_the_copied_frame_before_cpu_replay() {
        let words = region();
        words[7].store(sdma_va_tag, Ordering::Release);
        let mut q = queue::start(&words).unwrap();
        assert_eq!(q.push(&guarded_body(1, 1, 0, 0)), Ok(true));
        words[22].store(1, Ordering::Relaxed);
        words[23].store(1, Ordering::Relaxed);
        words[36].store(0x906000, Ordering::Relaxed);
        words[37].store(2, Ordering::Relaxed);
        words[output_end / 4 - 1].store(u32::MAX, Ordering::Relaxed);
        words[6].store(1, Ordering::Relaxed);
        words[5].store(1, Ordering::Release);
        let mut pixels = std::vec![0; rgb8_frame_byte_length];
        let mut stage = rgb8_frame_stage::try_new(&mut pixels).unwrap();
        assert_eq!(q.receive(&mut stage, || false), Err("sdma_receipt"));
        assert_eq!(stage.rows_staged(), 0);

        words[36].store(0x904000, Ordering::Relaxed);
        q.wait(|| false).unwrap();
        q.stage_frame(&mut stage).unwrap();
        words[36].store(0x906000, Ordering::Relaxed);
        assert_eq!(q.finish(), Err("sdma_receipt"));
        assert!(stage.is_complete());
        // Follow the runtime's discard path. No presenter gets this generation.
        let _ = stage.completion().unwrap();
        let mut replay = stage.recycle().unwrap();
        replay.stage_row(0, &[0x47; rgb8_frame_row_bytes]).unwrap();
        assert_eq!(replay.rows_staged(), 1);
        assert!(pixels[..rgb8_frame_row_bytes].iter().all(|&v| v == 0x47));
        assert!(pixels[rgb8_frame_row_bytes..].iter().all(|&v| v == 0));
    }

    #[test]
    fn guarded_requires_the_exact_active_command_page_before_and_after_staging() {
        let words = region();
        words[7].store(sdma_va_tag, Ordering::Release);
        let mut q = queue::start(&words).unwrap();
        for (sequence, ops, layers, chunks) in [(1, 327, 0, 1), (2, 328, 0, 2), (3, 1792, 24, 6)] {
            let first = guarded_body(sequence, ops, layers, 0);
            for offset in (0..ops + layers).step_by(327) {
                assert_eq!(words[4].load(Ordering::Acquire), sequence - 1);
                let end = offset + 327 >= ops + layers;
                assert_eq!(
                    q.push(&guarded_body(sequence, ops, layers, offset)),
                    Ok(end)
                );
            }
            assert_eq!(words[4].load(Ordering::Acquire), sequence);
            let slot = (sequence - 1) & 1;
            let ib = [0x904000, 0x906000][slot as usize];
            assert_eq!(
                q.sdma.unwrap().command_page(slot),
                Some(0x2_0000_0000 + u64::from(ib))
            );
            assert_eq!(words[12].load(Ordering::Relaxed), sequence);
            assert_eq!(words[13].load(Ordering::Relaxed), slot);
            for (word, expected) in words[14..22]
                .iter()
                .chain(&words[24..36])
                .zip(first[40..120].chunks_exact(4))
            {
                assert_eq!(word.load(Ordering::Relaxed).to_le_bytes(), expected);
            }
            // The request must not overwrite the previous successful receipt.
            assert_eq!(words[22].load(Ordering::Relaxed), sequence - 1);
            assert_eq!(
                words[36].load(Ordering::Relaxed),
                if sequence == 1 { 0 } else { ib ^ 0x2000 }
            );
            words[22].store(sequence, Ordering::Relaxed);
            words[23].store(slot + 1, Ordering::Relaxed);
            words[36].store(ib ^ 0x2000, Ordering::Relaxed);
            words[37].store(2, Ordering::Relaxed);
            words[6].store(1, Ordering::Relaxed);
            words[5].store(sequence, Ordering::Release);
            assert_eq!(q.wait(|| false), Err("sdma_receipt"));
            // Changing both the request and the echo must not authorize the other slot.
            words[32].store(ib ^ 0x2000, Ordering::Relaxed);
            assert_eq!(q.wait(|| false), Err("sdma_receipt"));
            words[32].store(ib, Ordering::Relaxed);
            words[36].store(ib, Ordering::Relaxed);
            assert_eq!(q.wait(|| false), Ok(()));
            for word in &words[12..38] {
                word.fetch_xor(1, Ordering::Relaxed);
                assert_eq!(q.finish(), Err("sdma_receipt"));
                word.fetch_xor(1, Ordering::Relaxed);
            }
            assert_eq!(q.finish(), Ok((sequence, chunks)));
            assert_eq!(q.push(&first), Err("sdma_packet"));
        }
        q.sequence = u32::MAX;
        assert_eq!(q.push(&guarded_body(1, 1, 0, 0)), Err("exhausted"));
    }
}
