//! One fixed, provisioned, opaque object for the native Enigma proof. The
//! coordinator owns the medium and supplies authoritative task incarnations
//! under the same exclusion that keeps the device and writer singular.
//! Disk bytes carry integrity and ordering evidence, never writer authority.

use super::native_storage_device::{sector_bytes, storage_error};
use crate::identity::{next_generation, task_identity};

const data_sectors: usize = 8;
pub(super) const extent_sectors: usize = 1 + 2 * (data_sectors + 1);
pub(super) const payload_capacity: usize = data_sectors * sector_bytes;
pub(super) const volume_magic: &[u8; 8] = b"ANMENG01";
const marker_magic: &[u8; 8] = b"ANMEPUB1";
const marker_checksum_offset: usize = sector_bytes - 4;

type sector = [u8; sector_bytes];

pub(super) trait media {
    fn read(&mut self, index: usize, destination: &mut sector) -> Result<(), storage_error>;
    fn write(&mut self, index: usize, source: &sector) -> Result<(), storage_error>;
    fn flush(&mut self) -> Result<(), storage_error>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum error {
    unprovisioned,
    corrupt,
    invalid_size,
    generation_exhausted,
    writer_exists,
    stale_writer,
    conflict,
    quarantined,
    io(storage_error),
    unpublished(storage_error),
    outcome_unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct writer {
    task: task_identity,
    epoch: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum snapshot<'a> {
    absent,
    present { generation: u64, bytes: &'a [u8] },
}

struct scratch<const N: usize>([u8; N]);

impl<const N: usize> Drop for scratch<N> {
    fn drop(&mut self) {
        for byte in &mut self.0 {
            // SAFETY: Each reference names a distinct live byte of this copy.
            unsafe { core::ptr::write_volatile(byte, 0) };
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct record {
    generation: u64,
    length: usize,
    body_checksum: u32,
}

impl record {
    fn start(self) -> usize {
        1 + ((self.generation - 1) % 2) as usize * (data_sectors + 1)
    }

    fn encode(self, bytes: &mut sector) {
        bytes.fill(0);
        bytes[..8].copy_from_slice(marker_magic);
        bytes[8..16].copy_from_slice(&self.generation.to_le_bytes());
        bytes[16..20].copy_from_slice(&(self.length as u32).to_le_bytes());
        bytes[20..24].copy_from_slice(&self.body_checksum.to_le_bytes());
        let checksum = extend_crc32c(0, &bytes[..marker_checksum_offset]);
        bytes[marker_checksum_offset..].copy_from_slice(&checksum.to_le_bytes());
    }

    fn decode(bytes: &sector, start: usize) -> Result<Option<Self>, error> {
        if bytes.iter().all(|&byte| byte == 0) {
            return Ok(None);
        }
        if &bytes[..8] != marker_magic
            || bytes[24..marker_checksum_offset]
                .iter()
                .any(|&byte| byte != 0)
            || bytes[marker_checksum_offset..]
                != extend_crc32c(0, &bytes[..marker_checksum_offset]).to_le_bytes()
        {
            return Err(error::corrupt);
        }
        let value = Self {
            generation: u64::from_le_bytes(bytes[8..16].try_into().expect("generation field")),
            length: u32::from_le_bytes(bytes[16..20].try_into().expect("length field")) as usize,
            body_checksum: u32::from_le_bytes(bytes[20..24].try_into().expect("checksum field")),
        };
        if value.generation == 0 || value.start() != start || value.length > payload_capacity {
            return Err(error::corrupt);
        }
        Ok(Some(value))
    }
}

// CRC32C detects accidental damage. It cannot authenticate media or identify
// a replay of an entire volume. This is the sector stream used in ADR 0060.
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

pub(super) struct store<M: media> {
    disk: M,
    value: scratch<payload_capacity>,
    recorded: Option<record>,
    active: Option<writer>,
    fence_epoch: u64,
    quarantined: bool,
}

impl<M: media> store<M> {
    pub(super) fn open(disk: M) -> Result<Self, error> {
        let mut result = Self {
            disk,
            value: scratch([0; payload_capacity]),
            recorded: None,
            active: None,
            fence_epoch: 0,
            quarantined: false,
        };
        result.recover()?;
        Ok(result)
    }

    pub(super) const fn medium(&self) -> &M {
        &self.disk
    }

    pub(super) const fn is_quarantined(&self) -> bool {
        self.quarantined
    }

    fn ensure_available(&self) -> Result<(), error> {
        if self.is_quarantined() {
            return Err(error::quarantined);
        }
        Ok(())
    }

    /// The admitted identity must come from the coordinator's live task admission.
    pub(super) fn grant_writer(&mut self, admitted: task_identity) -> Result<writer, error> {
        self.ensure_available()?;
        if self.active.is_some() {
            return Err(error::writer_exists);
        }
        let epoch = next_generation(self.fence_epoch)
            .ok_or(error::generation_exhausted)?
            .get();
        let lease = writer {
            task: admitted,
            epoch,
        };
        self.fence_epoch = epoch;
        self.active = Some(lease);
        Ok(lease)
    }

    fn check_writer(&self, current: task_identity, lease: writer) -> Result<(), error> {
        self.ensure_available()?;
        if lease.task != current || self.active != Some(lease) {
            return Err(error::stale_writer);
        }
        Ok(())
    }

    /// The coordinator resolves the exact retiring incarnation.
    pub(super) fn retire_writer(
        &mut self,
        current: task_identity,
        lease: writer,
    ) -> Result<(), error> {
        self.check_writer(current, lease)?;
        self.active = None;
        Ok(())
    }

    /// The coordinator independently resolves the current identity on each dispatch.
    pub(super) fn read(
        &self,
        current: task_identity,
        lease: writer,
    ) -> Result<snapshot<'_>, error> {
        self.check_writer(current, lease)?;
        Ok(match self.recorded {
            Some(record) => snapshot::present {
                generation: record.generation,
                bytes: &self.value.0[..record.length],
            },
            None => snapshot::absent,
        })
    }

    /// An expected generation of zero names an absent object. The current
    /// identity comes from the same trusted dispatch path as for a read.
    pub(super) fn commit(
        &mut self,
        current: task_identity,
        lease: writer,
        expected_generation: u64,
        payload: &[u8],
    ) -> Result<u64, error> {
        self.check_writer(current, lease)?;
        if payload.len() > payload_capacity {
            return Err(error::invalid_size);
        }
        let previous_generation = self.recorded.map_or(0, |record| record.generation);
        if expected_generation != previous_generation {
            return Err(error::conflict);
        }
        let generation = next_generation(previous_generation)
            .ok_or(error::generation_exhausted)?
            .get();

        let mut buffer = scratch([0; sector_bytes]);
        let mut record = record {
            generation,
            length: payload.len(),
            body_checksum: 0,
        };
        if let Err(reason) = self.stage(&mut record, payload, &mut buffer.0) {
            self.quarantined = true;
            return Err(error::unpublished(reason));
        }
        if self.publish(record, payload, &mut buffer.0).is_err() {
            self.quarantined = true;
            return Err(error::outcome_unknown);
        }
        self.value.0[..payload.len()].copy_from_slice(payload);
        self.value.0[payload.len()..].fill(0);
        self.recorded = Some(record);
        Ok(generation)
    }

    fn recover(&mut self) -> Result<(), error> {
        let mut buffer = scratch([0; sector_bytes]);
        self.disk.read(0, &mut buffer.0).map_err(error::io)?;
        if &buffer.0[..8] != volume_magic || buffer.0[8..].iter().any(|&byte| byte != 0) {
            return Err(error::unprovisioned);
        }
        let start_a = 1;
        let start_b = start_a + data_sectors + 1;
        self.disk
            .read(start_a + data_sectors, &mut buffer.0)
            .map_err(error::io)?;
        let first = record::decode(&buffer.0, start_a)?;
        self.disk
            .read(start_b + data_sectors, &mut buffer.0)
            .map_err(error::io)?;
        let second = record::decode(&buffer.0, start_b)?;
        let newest = match (first, second) {
            (None, None) => return Ok(()),
            (Some(first), None) if first.generation == 1 => first,
            (Some(first), Some(second)) if first.generation.abs_diff(second.generation) == 1 => {
                if first.generation > second.generation {
                    first
                } else {
                    second
                }
            }
            _ => return Err(error::corrupt),
        };

        for index in 0..data_sectors {
            self.disk
                .read(newest.start() + index, &mut buffer.0)
                .map_err(error::io)?;
            let offset = index * sector_bytes;
            self.value.0[offset..offset + sector_bytes].copy_from_slice(&buffer.0);
        }
        if self.value.0[newest.length..].iter().any(|&byte| byte != 0)
            || extend_crc32c(0, &self.value.0) != newest.body_checksum
        {
            return Err(error::corrupt);
        }
        self.recorded = Some(newest);
        Ok(())
    }

    fn stage(
        &mut self,
        record: &mut record,
        mut payload: &[u8],
        buffer: &mut sector,
    ) -> Result<(), storage_error> {
        for index in 0..data_sectors {
            let (head, tail) = payload.split_at(payload.len().min(sector_bytes));
            buffer[..head.len()].copy_from_slice(head);
            buffer[head.len()..].fill(0);
            self.disk.write(record.start() + index, buffer)?;
            record.body_checksum = extend_crc32c(record.body_checksum, buffer);
            payload = tail;
        }
        self.disk.flush()
    }

    fn publish(
        &mut self,
        record: record,
        mut payload: &[u8],
        buffer: &mut sector,
    ) -> Result<(), ()> {
        let marker_index = record.start() + data_sectors;
        record.encode(buffer);
        self.disk.write(marker_index, buffer).map_err(|_| ())?;
        self.disk.flush().map_err(|_| ())?;

        self.disk.read(marker_index, buffer).map_err(|_| ())?;
        if record::decode(buffer, record.start()).map_err(|_| ())? != Some(record) {
            return Err(());
        }
        for index in 0..data_sectors {
            let (head, tail) = payload.split_at(payload.len().min(sector_bytes));
            self.disk
                .read(record.start() + index, buffer)
                .map_err(|_| ())?;
            if buffer[..head.len()] != *head || buffer[head.len()..].iter().any(|&byte| byte != 0) {
                return Err(());
            }
            payload = tail;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{circle_id, task_id};

    type image = [sector; extent_sectors];

    #[derive(Clone, Copy)]
    struct fault {
        operation: usize,
        complete: bool,
    }

    struct disk {
        pending: image,
        durable: image,
        operations: usize,
        fault: Option<fault>,
        persist_writes: bool,
    }

    impl disk {
        fn blank() -> Self {
            let mut bytes = [[0; sector_bytes]; extent_sectors];
            bytes[0][..8].copy_from_slice(volume_magic);
            Self::boot(bytes)
        }

        fn boot(bytes: image) -> Self {
            Self {
                pending: bytes,
                durable: bytes,
                operations: 0,
                fault: None,
                persist_writes: false,
            }
        }

        fn next_fault(&mut self) -> Option<fault> {
            let operation = self.operations;
            self.operations += 1;
            self.fault.filter(|fault| fault.operation == operation)
        }

        fn apply(&mut self, operation: impl FnOnce(&mut Self)) -> Result<(), storage_error> {
            match self.next_fault() {
                Some(fault) => {
                    if fault.complete {
                        operation(self);
                    }
                    Err(storage_error::device_error)
                }
                None => {
                    operation(self);
                    Ok(())
                }
            }
        }
    }

    impl media for disk {
        fn read(&mut self, index: usize, destination: &mut sector) -> Result<(), storage_error> {
            self.apply(|disk| destination.copy_from_slice(&disk.pending[index]))
        }

        fn write(&mut self, index: usize, source: &sector) -> Result<(), storage_error> {
            assert!((1..extent_sectors).contains(&index));
            self.apply(|disk| {
                disk.pending[index] = *source;
                if disk.persist_writes {
                    disk.durable[index] = *source;
                }
            })
        }

        fn flush(&mut self) -> Result<(), storage_error> {
            self.apply(|disk| disk.durable = disk.pending)
        }
    }

    fn identity(generation: u64, circle_generation: u64) -> task_identity {
        task_identity::new(
            task_id::try_from_parts(3, generation).unwrap(),
            circle_id::try_from_parts(2, circle_generation).unwrap(),
        )
    }

    fn check_snapshot(disk: disk, expected: snapshot<'_>) {
        let mut mounted = store::open(disk).unwrap();
        let task = identity(1, 1);
        let lease = mounted.grant_writer(task).unwrap();
        assert_eq!(mounted.read(task, lease), Ok(expected));
    }

    #[test]
    fn committed_empty_and_full_binary_payload_survive_reopen() {
        assert_eq!(extend_crc32c(0, b"123456789"), 0xe306_9283);
        let mut mounted = store::open(disk::blank()).unwrap();
        let task = identity(1, 1);
        let lease = mounted.grant_writer(task).unwrap();
        assert_eq!(mounted.read(task, lease), Ok(snapshot::absent));
        assert_eq!(mounted.commit(task, lease, 0, &[]), Ok(1));
        check_snapshot(
            disk::boot(mounted.medium().durable),
            snapshot::present {
                generation: 1,
                bytes: &[],
            },
        );

        let payload = core::array::from_fn::<_, payload_capacity, _>(|index| (index % 251) as u8);
        assert_eq!(mounted.commit(task, lease, 1, &payload), Ok(2));
        assert_eq!(&mounted.medium().durable[18][..8], b"ANMEPUB1");
        assert_eq!(&mounted.medium().durable[18][8..16], &2u64.to_le_bytes());
        assert_eq!(
            &mounted.medium().durable[18][16..20],
            &4096u32.to_le_bytes()
        );
        check_snapshot(
            disk::boot(mounted.medium().durable),
            snapshot::present {
                generation: 2,
                bytes: &payload,
            },
        );
    }

    #[test]
    fn stale_fences_and_invalid_proposals_do_not_touch_media() {
        let mut mounted = store::open(disk::blank()).unwrap();
        let first = identity(1, 1);
        let next = identity(2, 1);
        let other_circle = identity(2, 2);
        let first_lease = mounted.grant_writer(first).unwrap();
        let before = mounted.medium().operations;
        assert_eq!(mounted.grant_writer(next), Err(error::writer_exists));
        assert_eq!(
            mounted.retire_writer(next, first_lease),
            Err(error::stale_writer)
        );
        mounted.retire_writer(first, first_lease).unwrap();
        let renewed_lease = mounted.grant_writer(first).unwrap();
        assert_eq!(
            mounted.commit(first, first_lease, 0, b"stale"),
            Err(error::stale_writer)
        );
        mounted.retire_writer(first, renewed_lease).unwrap();
        let next_lease = mounted.grant_writer(next).unwrap();
        assert_eq!(mounted.read(first, first_lease), Err(error::stale_writer));
        assert_eq!(
            mounted.commit(next, first_lease, 0, b"stale"),
            Err(error::stale_writer)
        );
        assert_eq!(
            mounted.commit(other_circle, next_lease, 0, b"wrong circle"),
            Err(error::stale_writer)
        );
        assert_eq!(
            mounted.commit(next, next_lease, 1, b"wrong generation"),
            Err(error::conflict)
        );
        assert_eq!(
            mounted.commit(next, next_lease, 0, &[0; payload_capacity + 1]),
            Err(error::invalid_size)
        );
        assert_eq!(mounted.medium().operations, before);
        assert_eq!(mounted.commit(next, next_lease, 0, b"valid"), Ok(1));
    }

    #[test]
    fn partially_overwritten_inactive_slot_preserves_verified_head() {
        let mut mounted = store::open(disk::blank()).unwrap();
        let task = identity(1, 1);
        let lease = mounted.grant_writer(task).unwrap();
        assert_eq!(mounted.commit(task, lease, 0, b"first"), Ok(1));
        assert_eq!(mounted.commit(task, lease, 1, b"head"), Ok(2));

        mounted.disk.persist_writes = true;
        mounted.disk.fault = Some(fault {
            operation: mounted.disk.operations + 3,
            complete: false,
        });
        let replacement = [0xaa; payload_capacity];
        assert_eq!(
            mounted.commit(task, lease, 2, &replacement),
            Err(error::unpublished(storage_error::device_error))
        );
        assert_eq!(mounted.medium().durable[1], [0xaa; sector_bytes]);
        assert_eq!(mounted.medium().durable[4], [0; sector_bytes]);
        check_snapshot(
            disk::boot(mounted.medium().durable),
            snapshot::present {
                generation: 2,
                bytes: b"head",
            },
        );
    }

    #[test]
    fn malformed_or_corrupt_head_never_returns_a_valid_predecessor() {
        let mut mounted = store::open(disk::blank()).unwrap();
        let task = identity(1, 1);
        let lease = mounted.grant_writer(task).unwrap();
        assert_eq!(mounted.commit(task, lease, 0, b"first"), Ok(1));
        assert_eq!(mounted.commit(task, lease, 1, b"head"), Ok(2));

        for (index, offset) in [(18, 16), (10, 2), (17, 511)] {
            let mut damaged = mounted.medium().durable;
            damaged[index][offset] ^= 1;
            assert_eq!(store::open(disk::boot(damaged)).err(), Some(error::corrupt));
        }
        let mut nonconsecutive = mounted.medium().durable;
        record {
            generation: 4,
            length: 4,
            body_checksum: 0,
        }
        .encode(&mut nonconsecutive[18]);
        assert_eq!(
            store::open(disk::boot(nonconsecutive)).err(),
            Some(error::corrupt)
        );
        let mut missing_predecessor = mounted.medium().durable;
        missing_predecessor[9].fill(0);
        assert_eq!(
            store::open(disk::boot(missing_predecessor)).err(),
            Some(error::corrupt)
        );
    }

    #[test]
    fn publication_boundary_separates_unpublished_from_unknown() {
        // Eight body writes, two barriers surrounding the marker write,
        // and read-back of the marker and all eight body sectors.
        let marker_write = data_sectors + 1;
        let final_flush = marker_write + 1;
        let end = final_flush + 2 + data_sectors;
        let task = identity(1, 1);
        let next = identity(2, 1);
        for operation in 0..end {
            for complete in [false, true] {
                let mut mounted = store::open(disk::blank()).unwrap();
                let lease = mounted.grant_writer(task).unwrap();
                mounted.disk.fault = Some(fault {
                    operation: mounted.disk.operations + operation,
                    complete,
                });
                let expected = if operation < marker_write {
                    error::unpublished(storage_error::device_error)
                } else {
                    error::outcome_unknown
                };
                assert_eq!(
                    mounted.commit(task, lease, 0, b"new"),
                    Err(expected),
                    "{operation} {complete}"
                );
                assert!(mounted.is_quarantined());
                let before = mounted.medium().operations;
                assert_eq!(mounted.read(task, lease), Err(error::quarantined));
                assert_eq!(mounted.retire_writer(task, lease), Err(error::quarantined));
                assert_eq!(mounted.grant_writer(next), Err(error::quarantined));
                assert_eq!(
                    mounted.commit(task, lease, 0, b"retry"),
                    Err(error::quarantined)
                );
                assert_eq!(mounted.medium().operations, before);

                let expected = if operation > final_flush || (operation == final_flush && complete)
                {
                    snapshot::present {
                        generation: 1,
                        bytes: b"new",
                    }
                } else {
                    snapshot::absent
                };
                check_snapshot(disk::boot(mounted.medium().durable), expected);
            }
        }
    }

    #[test]
    fn unprovisioned_media_and_failed_reads_remain_distinct_from_absence() {
        let mut unprovisioned = disk::blank();
        unprovisioned.pending[0][8] = 1;
        assert_eq!(store::open(unprovisioned).err(), Some(error::unprovisioned));

        let mut disk = disk::blank();
        disk.fault = Some(fault {
            operation: 1,
            complete: false,
        });
        assert_eq!(
            store::open(disk).err(),
            Some(error::io(storage_error::device_error))
        );
    }
}
