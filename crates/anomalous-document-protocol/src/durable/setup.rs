//! One opaque setup object on a dedicated five-sector proof extent.
//!
//! Sector zero is a fixed header. The other sectors hold two alternating
//! body/commit pairs, using the same flush ordering as the document proof.
//! The body carries a presence bit, so an empty object differs from absence.
//! Only provisioning may format. Opening the object always leaves media
//! unchanged, including after recovery of the older valid pair.

use super::{
    common, disk_identity, durable_error, publish_slot, put_u64, read_u32, read_u64, require_blank,
    seal, sector_count, sector_io, sector_size,
};

const length_offset: usize = 50;
const presence_offset: usize = 48;
const payload_offset: usize = 64;
const checksum_offset: usize = sector_size - 4;
pub const capacity: usize = checksum_offset - payload_offset;

/// Provisioning identity for the setup proof's separately granted disk extent.
pub const fn setup_identity() -> disk_identity {
    disk_identity {
        volume: u64::from_le_bytes(*b"ANSETUP1"),
        object: 1,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct checkpoint {
    generation: u64,
    present: bool,
    length: usize,
    payload: [u8; capacity],
}

impl checkpoint {
    fn new(generation: u64, snapshot: Option<&[u8]>) -> Result<Self, durable_error> {
        let bytes = snapshot.unwrap_or_default();
        let mut payload = [0; capacity];
        payload
            .get_mut(..bytes.len())
            .ok_or(durable_error::invalid_text)?
            .copy_from_slice(bytes);
        Ok(Self {
            generation,
            present: snapshot.is_some(),
            length: bytes.len(),
            payload,
        })
    }

    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub fn snapshot(&self) -> Option<&[u8]> {
        self.present.then_some(&self.payload[..self.length])
    }

    fn slot(&self) -> u64 {
        (self.generation - 1) % 2
    }

    fn envelope(&self, magic: &[u8; 8], identity: disk_identity) -> [u8; sector_size] {
        let mut bytes = common(magic, identity);
        put_u64(&mut bytes, 32, self.slot());
        put_u64(&mut bytes, 40, self.generation);
        bytes
    }

    fn body(&self, identity: disk_identity) -> [u8; sector_size] {
        let mut bytes = self.envelope(b"ANSTPBOD", identity);
        bytes[presence_offset] = u8::from(self.present);
        bytes[length_offset..length_offset + 2]
            .copy_from_slice(&(self.length as u16).to_le_bytes());
        bytes[payload_offset..payload_offset + self.length]
            .copy_from_slice(&self.payload[..self.length]);
        seal(&mut bytes);
        bytes
    }

    fn commit(&self, identity: disk_identity, body: &[u8; sector_size]) -> [u8; sector_size] {
        let mut bytes = self.envelope(b"ANSTPCMT", identity);
        bytes[payload_offset..payload_offset + 4]
            .copy_from_slice(&read_u32(body, checksum_offset).to_le_bytes());
        seal(&mut bytes);
        bytes
    }

    fn decode_pair(
        identity: disk_identity,
        slot: u64,
        body: &[u8; sector_size],
        commit: &[u8; sector_size],
    ) -> Option<Self> {
        let generation = read_u64(body, 40);
        let length = usize::from(u16::from_le_bytes(
            body[length_offset..length_offset + 2].try_into().ok()?,
        ));
        if generation == 0 || (generation - 1) % 2 != slot || length > capacity {
            return None;
        }
        let snapshot = match (body[presence_offset], length) {
            (0, 0) => None,
            (1, length) => Some(&body[payload_offset..payload_offset + length]),
            _ => return None,
        };
        let value = Self::new(generation, snapshot).ok()?;
        // Canonical re-encoding verifies the identity, reserved bytes and CRCs
        // as well as the binding between this complete body and its commit.
        (*body == value.body(identity) && *commit == value.commit(identity, body)).then_some(value)
    }

    fn publish<I: sector_io + ?Sized>(
        &self,
        io: &mut I,
        identity: disk_identity,
    ) -> Result<(), durable_error> {
        let body = self.body(identity);
        let commit = self.commit(identity, &body);
        publish_slot(io, self.slot(), &body, &commit)
    }
}

fn header(identity: disk_identity) -> [u8; sector_size] {
    let mut bytes = common(b"ANSTPHDR", identity);
    bytes[12..16].copy_from_slice(&(sector_count as u32).to_le_bytes());
    seal(&mut bytes);
    bytes
}

/// Explicit provisioning for a new disposable extent, including absent state.
pub fn format_disposable<I: sector_io + ?Sized>(
    io: &mut I,
    identity: disk_identity,
    initial: Option<&[u8]>,
) -> Result<(), durable_error> {
    let initial = checkpoint::new(1, initial)?;
    require_blank(io)?;
    io.write_sector(0, &header(identity))
        .map_err(|_| durable_error::outcome_unknown)?;
    initial.publish(io, identity)
}

/// Recover the latest complete generation without issuing a write or flush.
pub fn recover<I: sector_io + ?Sized>(
    io: &mut I,
    identity: disk_identity,
) -> Result<checkpoint, durable_error> {
    let mut body = [0; sector_size];
    io.read_sector(0, &mut body)
        .map_err(|_| durable_error::read_failed)?;
    if body != header(identity) {
        return Err(durable_error::invalid_header);
    }
    let mut commit = [0; sector_size];
    let mut slots = [None; 2];
    for (slot, entry) in slots.iter_mut().enumerate() {
        let slot = slot as u64;
        io.read_sector(1 + slot * 2, &mut body)
            .map_err(|_| durable_error::read_failed)?;
        io.read_sector(2 + slot * 2, &mut commit)
            .map_err(|_| durable_error::read_failed)?;
        *entry = checkpoint::decode_pair(identity, slot, &body, &commit);
    }
    match slots {
        [Some(left), Some(right)] => {
            let (older, newer) = if left.generation < right.generation {
                (left, right)
            } else {
                (right, left)
            };
            if older.generation.checked_add(1) != Some(newer.generation) {
                return Err(durable_error::ambiguous_checkpoint);
            }
            Ok(newer)
        }
        [Some(value), None] | [None, Some(value)] => Ok(value),
        [None, None] => Err(durable_error::no_valid_checkpoint),
    }
}

/// The caller grants a unique transport for this one object. On uncertain
/// publication, even cached reads fail until a fresh owner can recover.
pub struct store<I> {
    io: I,
    identity: disk_identity,
    current: checkpoint,
    quarantined: bool,
}

impl<I: sector_io> store<I> {
    pub fn open(mut io: I, identity: disk_identity) -> Result<Self, durable_error> {
        let current = recover(&mut io, identity)?;
        Ok(Self {
            io,
            identity,
            current,
            quarantined: false,
        })
    }

    pub fn snapshot(&self) -> Result<Option<&[u8]>, durable_error> {
        if self.quarantined {
            return Err(durable_error::quarantined);
        }
        Ok(self.current.snapshot())
    }

    pub fn replace(&mut self, bytes: &[u8]) -> Result<(), durable_error> {
        if self.quarantined {
            return Err(durable_error::quarantined);
        }
        let generation = self
            .current
            .generation
            .checked_add(1)
            .ok_or(durable_error::sequence_exhausted)?;
        let next = checkpoint::new(generation, Some(bytes))?;
        if let Err(error) = next.publish(&mut self.io, self.identity) {
            self.quarantined = true;
            return Err(error);
        }
        self.current = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use self::std::vec::Vec;
    use super::*;
    use crate::durable::io_error;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum effect {
        read(u64),
        write(u64),
        flush,
    }

    #[derive(Clone)]
    struct disk {
        working: [[u8; sector_size]; sector_count],
        durable: [[u8; sector_size]; sector_count],
        effects: Vec<effect>,
        fail_at: Option<usize>,
        writes_and_flushes: usize,
    }

    impl disk {
        fn blank() -> Self {
            Self {
                working: [[0; sector_size]; sector_count],
                durable: [[0; sector_size]; sector_count],
                effects: Vec::new(),
                fail_at: None,
                writes_and_flushes: 0,
            }
        }

        fn after_effect(&mut self) -> Result<(), io_error> {
            self.writes_and_flushes += 1;
            if self.fail_at == Some(self.writes_and_flushes) {
                Err(io_error::failed)
            } else {
                Ok(())
            }
        }

        fn restart(&mut self) {
            self.working = self.durable;
            self.fail_at = None;
            self.effects.clear();
            self.writes_and_flushes = 0;
        }
    }

    impl sector_io for &mut disk {
        fn read_sector(
            &mut self,
            sector: u64,
            out: &mut [u8; sector_size],
        ) -> Result<(), io_error> {
            self.effects.push(effect::read(sector));
            *out = self.working[sector as usize];
            Ok(())
        }

        fn write_sector(&mut self, sector: u64, bytes: &[u8; sector_size]) -> Result<(), io_error> {
            self.effects.push(effect::write(sector));
            self.working[sector as usize] = *bytes;
            self.after_effect()
        }

        fn flush(&mut self) -> Result<(), io_error> {
            self.effects.push(effect::flush);
            self.durable = self.working;
            self.after_effect()
        }
    }

    #[test]
    fn setup_recovery_keeps_absence_empty_and_opaque_bytes_distinct() {
        use effect::*;
        let identity = setup_identity();
        let mut disk = disk::blank();
        assert_eq!(
            recover(&mut &mut disk, identity),
            Err(durable_error::invalid_header)
        );
        assert_eq!(disk.effects, [read(0)]);
        format_disposable(&mut &mut disk, identity, None).unwrap();
        disk.restart();
        {
            let mut service = store::open(&mut disk, identity).unwrap();
            assert_eq!(service.snapshot().unwrap(), None);
            service.replace(b"").unwrap();
        }
        assert_eq!(
            disk.effects,
            [
                read(0),
                read(1),
                read(2),
                read(3),
                read(4),
                write(3),
                flush,
                write(4),
                flush
            ]
        );
        disk.restart();
        let bytes = [0x80; capacity];
        {
            let mut service = store::open(&mut disk, identity).unwrap();
            assert_eq!(service.snapshot().unwrap(), Some(b"".as_slice()));
            assert_eq!(
                service.replace(&[0; capacity + 1]),
                Err(durable_error::invalid_text)
            );
            service.replace(&bytes).unwrap();
        }
        assert_eq!(
            disk.effects,
            [
                read(0),
                read(1),
                read(2),
                read(3),
                read(4),
                write(1),
                flush,
                write(2),
                flush
            ]
        );
        disk.restart();
        let recovered = recover(&mut &mut disk, identity).unwrap();
        assert_eq!(
            (recovered.generation(), recovered.snapshot()),
            (3, Some(bytes.as_slice()))
        );
        assert_eq!(disk.effects, [read(0), read(1), read(2), read(3), read(4)]);
    }

    #[test]
    fn setup_commit_uncertainty_requires_recovery_at_every_publication_boundary() {
        let identity = setup_identity();
        let mut initial = disk::blank();
        format_disposable(&mut &mut initial, identity, Some(b"prior")).unwrap();
        for boundary in 1..=4 {
            let mut disk = initial.clone();
            disk.restart();
            disk.fail_at = Some(boundary);
            {
                let mut service = store::open(&mut disk, identity).unwrap();
                assert_eq!(service.replace(b"new"), Err(durable_error::outcome_unknown));
                assert_eq!(service.snapshot(), Err(durable_error::quarantined));
                assert_eq!(service.replace(b"retry"), Err(durable_error::quarantined));
            }
            assert_eq!(disk.writes_and_flushes, boundary);
            disk.restart();
            let recovered = recover(&mut &mut disk, identity).unwrap();
            // A lost acknowledgement of the final flush can leave a complete
            // newer generation. Earlier cuts leave the initial pair intact.
            let expected = if boundary == 4 {
                b"new".as_slice()
            } else {
                b"prior".as_slice()
            };
            assert_eq!(recovered.snapshot(), Some(expected));
            assert_eq!(disk.writes_and_flushes, 0);
        }
    }

    #[test]
    fn setup_recovery_rejects_another_identity_and_conflicting_generations() {
        let identity = setup_identity();
        let foreign = disk_identity::try_new(identity.volume(), 2).unwrap();
        let mut disk = disk::blank();
        format_disposable(&mut &mut disk, identity, Some(b"one")).unwrap();
        disk.restart();
        assert_eq!(
            recover(&mut &mut disk, foreign),
            Err(durable_error::invalid_header)
        );
        assert_eq!(
            format_disposable(&mut &mut disk, identity, None),
            Err(durable_error::not_blank)
        );
        assert_eq!(disk.writes_and_flushes, 0);

        let unrelated = checkpoint::new(4, Some(b"four")).unwrap();
        unrelated.publish(&mut &mut disk, identity).unwrap();
        disk.restart();
        assert_eq!(
            recover(&mut &mut disk, identity),
            Err(durable_error::ambiguous_checkpoint)
        );
        assert_eq!(disk.writes_and_flushes, 0);
    }
}
