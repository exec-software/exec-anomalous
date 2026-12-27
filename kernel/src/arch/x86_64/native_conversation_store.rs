//! Opaque conversation snapshots for the opt-in renderer proof. The coordinator
//! admits the task, validates the application output and owns the sole IDE
//! device. Neither that task nor the on-disk records can choose an address.
//!
//! The host provisions a blank private extent at LBA 32 with the selected
//! volume marker and 504 zero bytes. The guest never formats or upgrades it.
//! Each slot has zero-padded data and a separately flushed publication record.
//! The controller selects the layout and history page, never disk contents.
//! Page zero preserves the original two slots. Each additional page has its
//! own generation pair and uses the provisioned image's 0xa5 guard pattern
//! as its virgin state. All pages share the same read-only volume marker.
//! CRC32C detects accidental damage under the assumptions of ADR 0060. It
//! grants no authority and cannot detect a rollback of the entire volume.

use super::native_storage_device::{sector_bytes, storage_error};
#[cfg(feature = "native_renderer_baseline_test")]
use anomalous_native_runtime::renderer_bridge::history_pages;

// Only this module constructs layouts. The device also bounds every command
// to the selected extent, including when both formats are compiled in.
#[derive(Clone, Copy)]
pub(super) struct layout {
    volume: &'static [u8; 8],
    marker: &'static [u8; 8],
    data_sectors: usize,
    maximum: usize,
    page: u32,
}

#[cfg(any(test, not(feature = "native_renderer_baseline_test")))]
pub(super) const legacy: &layout = &layout {
    volume: b"ANMCVOL1",
    marker: b"ANMCSLT1",
    data_sectors: 6,
    maximum: 3051,
    page: 0,
};

#[cfg(feature = "native_renderer_baseline_test")]
pub(super) const baseline: &layout = &layout {
    volume: b"ANMCVOL2",
    marker: b"ANMCSLT2",
    data_sectors: 128,
    maximum: 65_536,
    page: 0,
};

#[cfg(feature = "native_renderer_baseline_test")]
pub(super) fn history(page: usize) -> Result<layout, error> {
    // The 1 MiB image has exactly 24 reserved 72-sector strides past LBA 319.
    const _: () = assert!(history_pages == 25);
    match page {
        0 => Ok(*baseline),
        1..history_pages => Ok(layout {
            volume: baseline.volume,
            marker: b"ANMCHS01",
            data_sectors: 32,
            maximum: 32 * sector_bytes,
            page: page as u32,
        }),
        _ => Err(error::invalid_page),
    }
}

impl layout {
    pub(super) const fn extent_sectors(&self) -> usize {
        1 + 2 * (self.data_sectors + 1)
    }

    #[cfg(feature = "native_renderer_baseline_test")]
    pub(super) const fn page(&self) -> u32 {
        self.page
    }
}

const checksum_offset: usize = sector_bytes - 4;
type sector = [u8; sector_bytes];

pub(super) trait media {
    fn read(
        &mut self,
        format: &layout,
        index: usize,
        destination: &mut sector,
    ) -> Result<(), storage_error>;
    fn write(
        &mut self,
        format: &layout,
        index: usize,
        source: &sector,
    ) -> Result<(), storage_error>;
    fn flush(&mut self, format: &layout) -> Result<(), storage_error>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum error {
    unprovisioned,
    corrupt,
    invalid_size,
    #[cfg(feature = "native_renderer_baseline_test")]
    invalid_page,
    exhausted,
    io(storage_error),
    publication_uncertain(storage_error),
    verification_failed,
}

impl From<storage_error> for error {
    fn from(value: storage_error) -> Self {
        Self::io(value)
    }
}

struct scratch(sector);

impl Drop for scratch {
    fn drop(&mut self) {
        for byte in &mut self.0 {
            // SAFETY: Each reference names a distinct live byte of this
            // private copy. Clearing must survive dead-store elimination.
            unsafe { core::ptr::write_volatile(byte, 0) };
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct record {
    generation: u64,
    length: usize,
    checksum: u32,
}

impl record {
    fn start(self, format: &layout) -> usize {
        1 + ((self.generation - 1) % 2) as usize * (format.data_sectors + 1)
    }

    fn encode(self, format: &layout, bytes: &mut sector) {
        bytes.fill(0);
        bytes[..8].copy_from_slice(format.marker);
        bytes[8..16].copy_from_slice(&self.generation.to_le_bytes());
        bytes[16..20].copy_from_slice(&(self.length as u32).to_le_bytes());
        bytes[20..24].copy_from_slice(&self.checksum.to_le_bytes());
        bytes[24..28].copy_from_slice(&format.page.to_le_bytes());
        let checksum = crc32c(&bytes[..checksum_offset]);
        bytes[checksum_offset..].copy_from_slice(&checksum.to_le_bytes());
    }

    fn decode(format: &layout, bytes: &sector, start: usize) -> Option<Self> {
        if &bytes[..8] != format.marker
            || bytes[24..28] != format.page.to_le_bytes()
            || bytes[28..checksum_offset].iter().any(|&byte| byte != 0)
            || crc32c(&bytes[..checksum_offset]).to_le_bytes() != bytes[checksum_offset..]
        {
            return None;
        }
        let value = Self {
            generation: u64::from_le_bytes(bytes[8..16].try_into().ok()?),
            length: u32::from_le_bytes(bytes[16..20].try_into().ok()?) as usize,
            checksum: u32::from_le_bytes(bytes[20..24].try_into().ok()?),
        };
        (value.generation != 0
            && value.start(format) == start
            && (1..=format.maximum).contains(&value.length))
        .then_some(value)
    }
}

fn crc32c(bytes: &[u8]) -> u32 {
    extend_crc32c(0, bytes)
}

fn extend_crc32c(previous: u32, bytes: &[u8]) -> u32 {
    let mut value = !previous;
    for &byte in bytes {
        value ^= u32::from(byte);
        for _ in 0..8 {
            value = (value >> 1) ^ (0x82f6_3b78 & 0u32.wrapping_sub(value & 1));
        }
    }
    !value
}

// Stream one sector at a time. A save compares against the live proposal,
// so the controller never needs another full snapshot for verification.
enum target<'a> {
    load(&'a mut [u8]),
    compare(&'a [u8]),
}

// Only a completely blank provisioned volume may fall back to the original
// firmware snapshot. A read error is never evidence of a missing generation.
fn recover(
    format: &layout,
    disk: &mut impl media,
    buffer: &mut scratch,
    mut output: target<'_>,
) -> Result<Option<(record, bool)>, error> {
    let header = &mut buffer.0;
    disk.read(format, 0, header)?;
    if &header[..8] != format.volume || header[8..].iter().any(|&byte| byte != 0) {
        return Err(error::unprovisioned);
    }

    let data_sectors = format.data_sectors;
    let virgin_byte = if format.page == 0 { 0 } else { 0xa5 };
    let mut blank = true;
    let mut slots = [None; 2];
    for (index, slot) in slots.iter_mut().enumerate() {
        let start = 1 + index * (data_sectors + 1);
        disk.read(format, start + data_sectors, header)?;
        blank &= header.iter().all(|&byte| byte == virgin_byte);
        *slot = record::decode(format, header, start);
    }
    if blank {
        for start in [1, 2 + data_sectors] {
            for index in start..start + data_sectors {
                disk.read(format, index, header)?;
                if header.iter().any(|&byte| byte != virgin_byte) {
                    return Err(error::corrupt);
                }
            }
        }
        return Ok(None);
    }

    // Two well-formed publication records must belong to consecutive
    // generations. A torn replacement may leave an old marker on a new body.
    if let [Some(first), Some(second)] = slots {
        if first.generation.abs_diff(second.generation) != 1 {
            return Err(error::corrupt);
        }
        if first.generation < second.generation {
            slots.swap(0, 1);
        }
    }
    for slot in slots.into_iter().flatten() {
        let mut matches = match &output {
            target::load(destination) => destination.len() >= slot.length,
            target::compare(payload) => payload.len() == slot.length,
        };
        let mut checksum = 0;
        let mut padded = true;
        for offset in 0..data_sectors {
            let sector = &mut buffer.0;
            disk.read(format, slot.start(format) + offset, sector)?;
            let start = offset * sector_bytes;
            let used = slot.length.saturating_sub(start).min(sector_bytes);
            padded &= sector[used..].iter().all(|&byte| byte == 0);
            if used != 0 {
                let bytes = &sector[..used];
                checksum = extend_crc32c(checksum, bytes);
                if matches {
                    let range = start..start + used;
                    match &mut output {
                        target::load(destination) => destination[range].copy_from_slice(bytes),
                        target::compare(payload) => matches = &payload[range] == bytes,
                    }
                }
            }
        }
        if padded && checksum == slot.checksum {
            // A valid but oversized generation shadows its predecessor.
            // The caller's buffer size must never select an older snapshot.
            if !matches && matches!(output, target::load(_)) {
                return Err(error::invalid_size);
            }
            return Ok(Some((slot, matches)));
        }
    }
    Err(error::corrupt)
}

#[cfg(any(test, not(feature = "native_renderer_baseline_test")))]
pub(super) fn load(
    disk: &mut impl media,
    destination: &mut [u8; 4096],
) -> Result<Option<usize>, error> {
    load_from(legacy, disk, destination)
}

#[cfg(all(test, feature = "native_renderer_baseline_test"))]
pub(super) fn load_baseline(
    disk: &mut impl media,
    destination: &mut [u8],
) -> Result<Option<usize>, error> {
    load_history(disk, 0, destination)
}

#[cfg(feature = "native_renderer_baseline_test")]
pub(super) fn load_history(
    disk: &mut impl media,
    page: usize,
    destination: &mut [u8],
) -> Result<Option<usize>, error> {
    let format = history(page).inspect_err(|_| destination.fill(0))?;
    load_from(&format, disk, destination)
}

fn load_from(
    format: &layout,
    disk: &mut impl media,
    destination: &mut [u8],
) -> Result<Option<usize>, error> {
    let mut buffer = scratch([0; sector_bytes]);
    let result = recover(format, disk, &mut buffer, target::load(destination))
        .map(|found| found.map(|(active, _)| active.length));
    // A failed read, damaged candidate or shorter fallback must not expose
    // bytes streamed from a rejected generation, even in the unused suffix.
    let used = result.as_ref().ok().copied().flatten().unwrap_or(0);
    destination[used..].fill(0);
    result
}

#[cfg(any(test, not(feature = "native_renderer_baseline_test")))]
pub(super) fn commit(disk: &mut impl media, payload: &[u8]) -> Result<bool, error> {
    commit_to(legacy, disk, payload)
}

#[cfg(all(test, feature = "native_renderer_baseline_test"))]
pub(super) fn commit_baseline(disk: &mut impl media, payload: &[u8]) -> Result<bool, error> {
    commit_history(disk, 0, payload)
}

#[cfg(feature = "native_renderer_baseline_test")]
pub(super) fn commit_history(
    disk: &mut impl media,
    page: usize,
    payload: &[u8],
) -> Result<bool, error> {
    commit_to(&history(page)?, disk, payload)
}

/// Returns false only for an exact byte match. The caller stops the proof
/// on error. After publication begins, only fresh recovery can settle whether
/// an unacknowledged write survived. The transport never retries failed I/O.
fn commit_to(format: &layout, disk: &mut impl media, payload: &[u8]) -> Result<bool, error> {
    if !(1..=format.maximum).contains(&payload.len()) {
        return Err(error::invalid_size);
    }
    let mut buffer = scratch([0; sector_bytes]);
    let generation = match recover(format, disk, &mut buffer, target::compare(payload))? {
        Some((_, true)) => return Ok(false),
        Some((active, false)) => active.generation.checked_add(1).ok_or(error::exhausted)?,
        None => 1,
    };
    let next = record {
        generation,
        length: payload.len(),
        checksum: crc32c(payload),
    };
    let start = next.start(format);
    let mut chunks = payload.chunks(sector_bytes);
    for offset in 0..format.data_sectors {
        let bytes = chunks.next().unwrap_or_default();
        buffer.0[..bytes.len()].copy_from_slice(bytes);
        buffer.0[bytes.len()..].fill(0);
        disk.write(format, start + offset, &buffer.0)?;
    }
    disk.flush(format)?;
    next.encode(format, &mut buffer.0);
    disk.write(format, start + format.data_sectors, &buffer.0)
        .and_then(|()| disk.flush(format))
        .map_err(error::publication_uncertain)?;

    match recover(format, disk, &mut buffer, target::compare(payload)) {
        Ok(Some((observed, true))) if observed == next => Ok(true),
        Err(error::io(cause)) => Err(error::publication_uncertain(cause)),
        _ => Err(error::verification_failed),
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::{vec, vec::Vec};

    const maximum: usize = legacy.maximum;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum operation {
        read(usize),
        write(usize),
        flush,
    }

    #[derive(Clone)]
    struct image {
        sectors: Vec<sector>,
        log: Vec<operation>,
        fail_at: Option<usize>,
        discard_write: Option<usize>,
    }

    impl image {
        fn provision() -> Self {
            Self::blank(legacy)
        }

        fn blank(format: &layout) -> Self {
            let mut disk = Self {
                sectors: vec![[0; sector_bytes]; format.extent_sectors()],
                log: Vec::new(),
                fail_at: None,
                discard_write: None,
            };
            disk.sectors[0][..8].copy_from_slice(format.volume);
            if format.page != 0 {
                disk.sectors[1..].fill([0xa5; sector_bytes]);
            }
            disk
        }

        fn event(&mut self, op: operation) -> Result<(), storage_error> {
            let index = self.log.len();
            self.log.push(op);
            if self.fail_at == Some(index) {
                return Err(storage_error::device_error);
            }
            Ok(())
        }

        fn expect_payload(&mut self, bytes: &[u8]) {
            let mut destination = [0xa5; 4096];
            assert_eq!(load(self, &mut destination), Ok(Some(bytes.len())));
            assert_eq!(&destination[..bytes.len()], bytes);
            assert!(destination[bytes.len()..].iter().all(|&byte| byte == 0));
        }

        fn expect_rejected(&mut self, reason: error) {
            self.log.clear();
            let mut destination = [0xa5; 4096];
            assert_eq!(load(self, &mut destination), Err(reason));
            assert_eq!(destination, [0; 4096]);
            assert_eq!(commit(self, b"[]"), Err(reason));
            assert!(self.log.iter().all(|op| matches!(op, operation::read(_))));
        }
    }

    impl media for image {
        fn read(
            &mut self,
            format: &layout,
            index: usize,
            destination: &mut sector,
        ) -> Result<(), storage_error> {
            assert!(index < format.extent_sectors());
            self.event(operation::read(index))?;
            *destination = self.sectors[index];
            Ok(())
        }

        fn write(
            &mut self,
            format: &layout,
            index: usize,
            source: &sector,
        ) -> Result<(), storage_error> {
            assert!((1..format.extent_sectors()).contains(&index));
            self.event(operation::write(index))?;
            if self.discard_write != Some(index) {
                self.sectors[index] = *source;
            }
            Ok(())
        }

        fn flush(&mut self, _: &layout) -> Result<(), storage_error> {
            self.event(operation::flush)
        }
    }

    #[test]
    fn requires_provisioned_blank_media_before_firmware_fallback() {
        let mut disk = image::provision();
        let mut destination = [0xa5; 4096];
        assert_eq!(load(&mut disk, &mut destination), Ok(None));
        assert_eq!(destination, [0; 4096]);
        assert_eq!(disk.log.len(), 15);
        for (sector, byte) in [(0, 0), (0, 511), (1, 42), (7, 0), (13, 511), (14, 511)] {
            let mut damaged = disk.clone();
            damaged.sectors[sector][byte] ^= 1;
            damaged.expect_rejected(if sector == 0 {
                error::unprovisioned
            } else {
                error::corrupt
            });
        }
        disk.log.clear();
        assert_eq!(commit(&mut disk, &[]), Err(error::invalid_size));
        assert_eq!(commit(&mut disk, &[0; 3052]), Err(error::invalid_size));
        assert!(disk.log.is_empty());
    }

    #[test]
    fn commits_exact_bytes_with_two_barriers_and_suppresses_noop() {
        use operation::{flush, read, write};

        assert_eq!(crc32c(b"123456789"), 0xe306_9283);
        let mut disk = image::provision();
        let body = [0x51; maximum];
        assert_eq!(commit(&mut disk, &body), Ok(true));
        assert_eq!(
            &disk.log[15..],
            &[
                write(1),
                write(2),
                write(3),
                write(4),
                write(5),
                write(6),
                flush,
                write(7),
                flush,
                read(0),
                read(7),
                read(14),
                read(1),
                read(2),
                read(3),
                read(4),
                read(5),
                read(6),
            ]
        );
        assert_eq!(&disk.sectors[7][..8], b"ANMCSLT1");
        assert_eq!(&disk.sectors[7][8..16], &1u64.to_le_bytes());
        assert_eq!(&disk.sectors[7][16..20], &3051u32.to_le_bytes());
        assert!(disk.sectors[7][24..checksum_offset].iter().all(|&b| b == 0));
        disk.expect_payload(&body);
        disk.log.clear();
        assert_eq!(commit(&mut disk, &body), Ok(false));
        assert!(disk.log.iter().all(|event| matches!(event, read(_))));
        assert_eq!(commit(&mut disk, b"[1]"), Ok(true));
        assert_eq!(&disk.sectors[14][8..16], &2u64.to_le_bytes());
        disk.expect_payload(b"[1]");
        assert_eq!(commit(&mut disk, b"[]"), Ok(true));
        assert_eq!(&disk.sectors[7][8..16], &3u64.to_le_bytes());
        disk.expect_payload(b"[]");
        assert!(
            disk.sectors[1..7].as_flattened()[2..]
                .iter()
                .all(|&byte| byte == 0)
        );
    }

    #[test]
    fn corrupt_sibling_recovers_and_can_be_replaced_without_erasing_survivor() {
        let mut disk = image::provision();
        assert_eq!(commit(&mut disk, b"[1]"), Ok(true));
        assert_eq!(commit(&mut disk, b"[2]"), Ok(true));
        for (sector, byte) in [(8, 0), (13, 511), (14, 0), (14, 8), (14, 16), (14, 511)] {
            let mut damaged = disk.clone();
            damaged.sectors[sector][byte] ^= 1;
            damaged.expect_payload(b"[1]");
            assert_eq!(commit(&mut damaged, b"[3]"), Ok(true));
            assert_eq!(damaged.sectors[..8], disk.sectors[..8]);
            damaged.expect_payload(b"[3]");
        }
        disk.sectors[1][2] ^= 1;
        disk.expect_payload(b"[2]");
        disk.sectors[8][2] ^= 1;
        disk.expect_rejected(error::corrupt);
    }

    #[test]
    fn rejects_impossible_publications_and_generation_overflow_without_writing() {
        let mut disk = image::provision();
        assert_eq!(commit(&mut disk, b"[]"), Ok(true));
        let first = record::decode(legacy, &disk.sectors[7], 1).unwrap();
        for (generation, length) in [(0, 2), (2, 2), (1, 0), (1, maximum + 1)] {
            record {
                generation,
                length,
                ..first
            }
            .encode(legacy, &mut disk.sectors[7]);
            disk.expect_rejected(error::corrupt);
        }
        record {
            generation: u64::MAX,
            ..first
        }
        .encode(legacy, &mut disk.sectors[7]);
        disk.expect_payload(b"[]");
        disk.log.clear();
        assert_eq!(commit(&mut disk, b"[]"), Ok(false));
        assert_eq!(commit(&mut disk, b"[1]"), Err(error::exhausted));
        assert!(
            disk.log
                .iter()
                .all(|event| matches!(event, operation::read(_)))
        );
        disk.sectors[8] = disk.sectors[1];
        record {
            generation: 2,
            ..first
        }
        .encode(legacy, &mut disk.sectors[14]);
        disk.expect_rejected(error::corrupt);
    }

    #[test]
    fn every_command_failure_stops_immediately_and_preserves_a_complete_snapshot() {
        let mut original = image::provision();
        assert_eq!(commit(&mut original, b"[1]"), Ok(true));
        original.log.clear();
        // Nine recovery reads, six writes, flush, publication, flush,
        // then nine readback commands. Failed writes here do not land.
        for cut in 0..27 {
            let mut disk = original.clone();
            disk.fail_at = Some(cut);
            let reason = if cut < 16 {
                error::io(storage_error::device_error)
            } else {
                error::publication_uncertain(storage_error::device_error)
            };
            assert_eq!(commit(&mut disk, b"[2]"), Err(reason));
            assert_eq!(disk.log.len(), cut + 1);
            disk.fail_at = None;
            disk.expect_payload(if cut <= 16 { b"[1]" } else { b"[2]" });
        }
        for discarded in [8, 14] {
            let mut disk = original.clone();
            disk.discard_write = Some(discarded);
            assert_eq!(commit(&mut disk, b"[2]"), Err(error::verification_failed));
            disk.expect_payload(b"[1]");
        }
        original.fail_at = Some(8);
        let mut destination = [0xa5; 4096];
        assert_eq!(
            load(&mut original, &mut destination),
            Err(error::io(storage_error::device_error))
        );
        assert_eq!(destination, [0; 4096]);
    }

    #[test]
    fn every_sector_prefix_tear_during_slot_reuse_keeps_old_or_new_generation() {
        let mut old = image::provision();
        assert_eq!(commit(&mut old, &[1; maximum]), Ok(true));
        assert_eq!(commit(&mut old, b"[2]"), Ok(true));
        let mut new = old.clone();
        let replacement = [3; maximum];
        assert_eq!(commit(&mut new, &replacement), Ok(true));
        for index in 1..=7 {
            for prefix in 0..=sector_bytes {
                old.sectors[index][..prefix].copy_from_slice(&new.sectors[index][..prefix]);
                old.log.clear();
                if index == 7 && old.sectors[7] == new.sectors[7] {
                    old.expect_payload(&replacement);
                } else {
                    old.expect_payload(b"[2]");
                }
            }
        }
    }

    #[cfg(feature = "native_renderer_baseline_test")]
    #[test]
    fn history_accepts_only_bounded_pages_and_fully_virgin_extents() {
        let mut disk = image::blank(&history(1).unwrap());
        let mut destination = [0x55; 8];
        for page in [25, usize::MAX] {
            assert_eq!(
                load_history(&mut disk, page, &mut destination),
                Err(error::invalid_page)
            );
            assert_eq!(destination, [0; 8]);
            assert_eq!(
                commit_history(&mut disk, page, b"x"),
                Err(error::invalid_page)
            );
        }
        for payload in [&[][..], &vec![7; 16_385]] {
            assert_eq!(
                commit_history(&mut disk, 1, payload),
                Err(error::invalid_size)
            );
        }
        assert!(disk.log.is_empty());
        assert_eq!(load_history(&mut disk, 1, &mut destination), Ok(None));
        assert_eq!(disk.log.len(), 67);
        disk.sectors[0][7] = b'1';
        assert_eq!(
            commit_history(&mut disk, 1, b"x"),
            Err(error::unprovisioned)
        );
        disk.sectors[0][7] = b'2';
        for index in 1..=66 {
            disk.sectors[index][511] = 0;
            assert_eq!(
                load_history(&mut disk, 1, &mut destination),
                Err(error::corrupt)
            );
            assert_eq!(commit_history(&mut disk, 1, b"x"), Err(error::corrupt));
            disk.sectors[index][511] = 0xa5;
        }
        disk.sectors[1..].fill([0; sector_bytes]);
        assert_eq!(
            load_history(&mut disk, 1, &mut destination),
            Err(error::corrupt)
        );
        assert_eq!(commit_history(&mut disk, 1, b"x"), Err(error::corrupt));
        assert!(disk.log.iter().all(|op| matches!(op, operation::read(_))));
    }

    #[cfg(feature = "native_renderer_baseline_test")]
    #[test]
    fn history_publications_bind_page_and_parity_and_recover_a_complete_sibling() {
        use operation::{flush, read, write};

        let mut disk = image::blank(&history(24).unwrap());
        let mut destination = vec![0x55; 16_384];
        assert_eq!(commit_history(&mut disk, 24, b"old"), Ok(true));
        assert!(disk.log[67..99].iter().copied().eq((1..=32).map(write)));
        assert_eq!(
            disk.log[99..105],
            [flush, write(33), flush, read(0), read(33), read(66)]
        );
        assert_eq!(&disk.sectors[33][..8], b"ANMCHS01");
        assert_eq!(&disk.sectors[33][24..28], &24u32.to_le_bytes());
        assert!(disk.sectors[33][28..508].iter().all(|&b| b == 0));
        assert_eq!(
            &disk.sectors[33][508..],
            &crc32c(&disk.sectors[33][..508]).to_le_bytes()
        );
        assert!(disk.sectors[34..].as_flattened().iter().all(|&b| b == 0xa5));
        disk.log.clear();
        assert_eq!(commit_history(&mut disk, 24, b"old"), Ok(false));
        // Present a correctly checksummed slot from page 24 as another page.
        assert_eq!(
            load_history(&mut disk, 1, &mut destination),
            Err(error::corrupt)
        );
        assert_eq!(commit_history(&mut disk, 1, b"new"), Err(error::corrupt));
        assert!(disk.log.iter().all(|op| matches!(op, read(_))));
        for byte in [8, 28] {
            let mut damaged = disk.clone();
            damaged.sectors[33][byte] += 1;
            let crc = crc32c(&damaged.sectors[33][..508]);
            damaged.sectors[33][508..].copy_from_slice(&crc.to_le_bytes());
            assert_eq!(
                load_history(&mut damaged, 24, &mut destination),
                Err(error::corrupt)
            );
        }

        let body = vec![0x25; 16_384];
        assert_eq!(commit_history(&mut disk, 24, &body), Ok(true));
        assert_eq!(&disk.sectors[66][8..16], &2u64.to_le_bytes());
        assert_eq!(
            load_history(&mut disk, 24, &mut destination),
            Ok(Some(body.len()))
        );
        assert_eq!(destination, body);
        assert_eq!(
            load_history(&mut disk, 24, &mut destination[..3]),
            Err(error::invalid_size)
        );
        disk.sectors[65][511] ^= 1;
        assert_eq!(load_history(&mut disk, 24, &mut destination), Ok(Some(3)));
        assert_eq!(&destination[..3], b"old");
        assert!(destination[3..].iter().all(|&b| b == 0));
        assert_eq!(commit_history(&mut disk, 24, b"new"), Ok(true));
        assert_eq!(load_history(&mut disk, 24, &mut destination), Ok(Some(3)));
        assert_eq!(&destination[..3], b"new");
    }

    #[cfg(feature = "native_renderer_baseline_test")]
    #[test]
    fn history_interrupted_writes_never_publish_partial_data() {
        let mut original = image::blank(&history(1).unwrap());
        let mut destination = [0x55; 3];
        let mut interrupted = original.clone();
        interrupted.fail_at = Some(100); // First record write, after the data flush.
        assert_eq!(
            commit_history(&mut interrupted, 1, b"old"),
            Err(error::publication_uncertain(storage_error::device_error))
        );
        assert_eq!(
            load_history(&mut interrupted, 1, &mut destination),
            Err(error::corrupt)
        );
        assert_eq!(destination, [0; 3]);

        assert_eq!(commit_history(&mut original, 1, b"old"), Ok(true));
        original.log.clear();
        // 35 reads, 32 data writes, flush, record, flush, 35 readbacks.
        for cut in 0..105 {
            let mut disk = original.clone();
            disk.fail_at = Some(cut);
            let reason = if cut < 68 {
                error::io(storage_error::device_error)
            } else {
                error::publication_uncertain(storage_error::device_error)
            };
            assert_eq!(commit_history(&mut disk, 1, b"new"), Err(reason));
            assert_eq!(disk.log.len(), cut + 1);
            disk.fail_at = None;
            assert_eq!(load_history(&mut disk, 1, &mut destination), Ok(Some(3)));
            assert_eq!(&destination, if cut <= 68 { b"old" } else { b"new" });
        }
        for index in [34, 65, 66] {
            let mut disk = original.clone();
            disk.discard_write = Some(index);
            assert_eq!(
                commit_history(&mut disk, 1, b"new"),
                Err(error::verification_failed)
            );
            assert_eq!(load_history(&mut disk, 1, &mut destination), Ok(Some(3)));
            assert_eq!(&destination, b"old");
        }
    }

    #[cfg(feature = "native_renderer_baseline_test")]
    #[test]
    fn baseline_and_legacy_require_their_own_provisioning_and_record_markers() {
        let mut small = image::provision();
        assert_eq!(commit(&mut small, b"[1]"), Ok(true));
        small.log.clear();
        let mut destination = [0xa5; 4096];
        assert_eq!(
            load_baseline(&mut small, &mut destination),
            Err(error::unprovisioned)
        );
        assert_eq!(destination, [0; 4096]);
        assert_eq!(
            commit_baseline(&mut small, b"[2]"),
            Err(error::unprovisioned)
        );
        assert_eq!(small.log, [operation::read(0); 2]);
        small.expect_payload(b"[1]");

        let mut large = image::blank(baseline);
        assert_eq!(large.sectors.len(), 259);
        assert_eq!(&large.sectors[0][..8], b"ANMCVOL2");
        large.expect_rejected(error::unprovisioned);
        assert_eq!(large.log, [operation::read(0); 2]);
        large.sectors[0][511] = 1;
        assert_eq!(
            load_baseline(&mut large, &mut destination),
            Err(error::unprovisioned)
        );
        large.sectors[0][511] = 0;
        large.sectors[257][511] = 1;
        assert_eq!(
            load_baseline(&mut large, &mut destination),
            Err(error::corrupt)
        );
        large.sectors[257][511] = 0;
        large.sectors[1] = small.sectors[1];
        large.sectors[129] = small.sectors[7];
        assert_eq!(
            load_baseline(&mut large, &mut destination),
            Err(error::corrupt)
        );
        assert_eq!(commit_baseline(&mut large, b"[2]"), Err(error::corrupt));
        assert!(large.log.iter().all(|op| matches!(op, operation::read(_))));
    }

    #[cfg(feature = "native_renderer_baseline_test")]
    #[test]
    fn baseline_streams_full_capacity_and_preserves_exact_noop_and_barriers() {
        use operation::{flush, read, write};
        let mut disk = image::blank(baseline);
        let mut destination = vec![0xa5; 65_536];
        assert_eq!(commit_baseline(&mut disk, &[]), Err(error::invalid_size));
        assert_eq!(
            commit_baseline(&mut disk, &vec![1; 65_537]),
            Err(error::invalid_size)
        );
        assert!(disk.log.is_empty());
        assert_eq!(load_baseline(&mut disk, &mut destination), Ok(None));
        assert!(destination.iter().all(|&b| b == 0));
        assert_eq!(disk.log.len(), 259);
        disk.log.clear();
        let mut body: Vec<_> = (0..65_536).map(|i| (i % 253) as u8).collect();
        assert_eq!(commit_baseline(&mut disk, &body), Ok(true));
        assert!(disk.log[259..387].iter().copied().eq((1..=128).map(write)));
        assert_eq!(
            disk.log[387..393],
            [flush, write(129), flush, read(0), read(129), read(258)]
        );
        assert!(disk.log[393..].iter().copied().eq((1..=128).map(read)));
        assert_eq!(&disk.sectors[129][..8], b"ANMCSLT2");
        assert_eq!(&disk.sectors[129][16..20], &65_536u32.to_le_bytes());
        assert_eq!(&disk.sectors[129][20..24], &crc32c(&body).to_le_bytes());
        assert!(
            disk.sectors[129][24..checksum_offset]
                .iter()
                .all(|&b| b == 0)
        );
        assert_eq!(load_baseline(&mut disk, &mut destination), Ok(Some(65_536)));
        assert_eq!(destination, body);
        disk.log.clear();
        assert_eq!(commit_baseline(&mut disk, &body), Ok(false));
        assert_eq!(disk.log.len(), 131);
        assert!(disk.log.iter().all(|op| matches!(op, read(_))));
        body[65_535] ^= 1;
        assert_eq!(commit_baseline(&mut disk, &body), Ok(true));
        assert_eq!(&disk.sectors[258][8..16], &2u64.to_le_bytes());
        assert_eq!(load_baseline(&mut disk, &mut destination), Ok(Some(65_536)));
        assert_eq!(destination, body);
        assert_eq!(commit_baseline(&mut disk, &body[..513]), Ok(true));
        assert!(
            disk.sectors[1..129].as_flattened()[513..]
                .iter()
                .all(|&b| b == 0)
        );
    }

    #[cfg(feature = "native_renderer_baseline_test")]
    #[test]
    fn baseline_recovery_never_truncates_or_leaks_a_rejected_candidate() {
        let mut disk = image::blank(baseline);
        assert_eq!(commit_baseline(&mut disk, b"old"), Ok(true));
        assert_eq!(commit_baseline(&mut disk, &vec![0x25; 65_535]), Ok(true));
        let mut small = [0xa5; 3];
        assert_eq!(
            load_baseline(&mut disk, &mut small),
            Err(error::invalid_size)
        );
        assert_eq!(small, [0; 3]);
        let mut destination = vec![0xa5; 65_536];
        disk.log.clear();
        disk.fail_at = Some(130);
        assert_eq!(
            load_baseline(&mut disk, &mut destination),
            Err(error::io(storage_error::device_error))
        );
        assert!(destination.iter().all(|&b| b == 0));
        disk.fail_at = None;
        for byte in [510, 511] {
            disk.sectors[257][byte] ^= 1;
            assert_eq!(load_baseline(&mut disk, &mut small), Ok(Some(3)));
            assert_eq!(&small, b"old");
            assert_eq!(load_baseline(&mut disk, &mut destination), Ok(Some(3)));
            assert_eq!(&destination[..3], b"old");
            assert!(destination[3..].iter().all(|&b| b == 0));
            disk.sectors[257][byte] ^= 1;
        }
    }

    #[cfg(feature = "native_renderer_baseline_test")]
    #[test]
    fn baseline_replacement_stops_on_every_failed_command_or_unverified_write() {
        let mut original = image::blank(baseline);
        assert_eq!(commit_baseline(&mut original, b"one"), Ok(true));
        assert_eq!(commit_baseline(&mut original, b"two"), Ok(true));
        original.log.clear();
        // 131 reads, 128 body sectors, flush, record, flush, 131 readbacks.
        for cut in 0..393 {
            let mut disk = original.clone();
            disk.fail_at = Some(cut);
            let reason = if cut < 260 {
                error::io(storage_error::device_error)
            } else {
                error::publication_uncertain(storage_error::device_error)
            };
            assert_eq!(commit_baseline(&mut disk, b"new"), Err(reason));
            assert_eq!(disk.log.len(), cut + 1);
            disk.fail_at = None;
            let mut destination = [0; 3];
            assert_eq!(load_baseline(&mut disk, &mut destination), Ok(Some(3)));
            assert_eq!(&destination, if cut <= 260 { b"two" } else { b"new" });
        }
        for discarded in [1, 128, 129] {
            let mut disk = original.clone();
            disk.discard_write = Some(discarded);
            assert_eq!(
                commit_baseline(&mut disk, &vec![7; 65_536]),
                Err(error::verification_failed)
            );
            let mut destination = [0; 3];
            assert_eq!(load_baseline(&mut disk, &mut destination), Ok(Some(3)));
            assert_eq!(&destination, b"two");
        }
    }
}
