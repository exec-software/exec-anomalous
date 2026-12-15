//! Host program-owned scalar storage. Handles name a live descriptor and
//! element offset. The arena never exposes an address or reuses a slot.

use super::{error, kind, maximum_memory_allocations, maximum_memory_cells, value};

const _: () = assert!(anomalous_program_flow::maximum_owned_scopes == 1);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum storage_kind {
    owned_integer,
    owned_byte,
    byte_buffer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct handle {
    descriptor: usize,
    offset: usize,
    storage: storage_kind,
}

impl handle {
    pub(super) const fn kind(self) -> kind {
        match self.storage {
            storage_kind::owned_integer => kind::pointer_integer,
            storage_kind::owned_byte => kind::pointer_byte,
            storage_kind::byte_buffer => kind::buffer_byte,
        }
    }

    pub(super) fn aliases(self, other: Self) -> bool {
        self.descriptor == other.descriptor && self.storage == other.storage
    }
}

#[derive(Clone, Copy)]
pub(super) struct frame_state {
    pub(super) scope: Option<u16>,
    pub(super) owned: Option<handle>,
    pub(super) owner_local: Option<usize>,
    pub(super) raw: Option<handle>,
}

impl frame_state {
    pub(super) const fn new() -> Self {
        Self {
            scope: None,
            owned: None,
            owner_local: None,
            raw: None,
        }
    }

    pub(super) fn idle(&self) -> bool {
        self.scope.is_none()
            && self.owned.is_none()
            && self.owner_local.is_none()
            && self.raw.is_none()
    }
}

#[derive(Clone, Copy)]
struct descriptor {
    start: usize,
    length: usize,
    storage: storage_kind,
}

pub(super) struct arena {
    descriptors: [Option<descriptor>; maximum_memory_allocations],
    cells: [i64; maximum_memory_cells],
    count: usize,
    used: usize,
}

impl arena {
    pub(super) const fn new() -> Self {
        Self {
            descriptors: [None; maximum_memory_allocations],
            cells: [0; maximum_memory_cells],
            count: 0,
            used: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.descriptors.fill(None);
        self.cells.fill(0);
        self.count = 0;
        self.used = 0;
    }

    pub(super) fn allocate(&mut self, count: i64, storage: storage_kind) -> Result<handle, error> {
        let length = usize::try_from(count.max(1)).map_err(|_| error::array_limit)?;
        let end = self
            .used
            .checked_add(length)
            .filter(|end| *end <= self.cells.len())
            .ok_or(error::array_limit)?;
        let slot = self
            .descriptors
            .get_mut(self.count)
            .ok_or(error::array_limit)?;
        *slot = Some(descriptor {
            start: self.used,
            length,
            storage,
        });
        self.cells[self.used..end].fill(0);
        let handle = handle {
            descriptor: self.count,
            offset: 0,
            storage,
        };
        self.count += 1;
        self.used = end;
        Ok(handle)
    }

    fn get(&self, handle: handle, storage: storage_kind) -> Result<descriptor, error> {
        if handle.storage != storage {
            return Err(error::invalid_state);
        }
        let slot = self.descriptors[..self.count]
            .get(handle.descriptor)
            .ok_or(error::invalid_state)?;
        let descriptor = slot.ok_or(error::buffer_released)?;
        if descriptor.storage != storage || handle.offset > descriptor.length {
            return Err(error::invalid_state);
        }
        Ok(descriptor)
    }

    pub(super) fn pointer_add(&self, pointer: handle, delta: i64) -> Result<handle, error> {
        let descriptor = self.pointer_descriptor(pointer)?;
        let offset = (pointer.offset as i64)
            .checked_add(delta)
            .and_then(|offset| usize::try_from(offset).ok())
            .filter(|offset| *offset <= descriptor.length)
            .ok_or(error::array_bounds)?;
        Ok(handle { offset, ..pointer })
    }

    fn pointer_descriptor(&self, pointer: handle) -> Result<descriptor, error> {
        match pointer.storage {
            storage_kind::owned_integer | storage_kind::owned_byte => {
                self.get(pointer, pointer.storage)
            }
            storage_kind::byte_buffer => Err(error::invalid_state),
        }
    }

    fn pointer_address(&self, pointer: handle) -> Result<usize, error> {
        let descriptor = self.pointer_descriptor(pointer)?;
        if pointer.offset == descriptor.length {
            return Err(error::array_bounds);
        }
        Ok(descriptor.start + pointer.offset)
    }

    pub(super) fn read_pointer(&self, pointer: handle) -> Result<i64, error> {
        Ok(self.cells[self.pointer_address(pointer)?])
    }

    pub(super) fn write_pointer(&mut self, pointer: handle, item: value<'_>) -> Result<(), error> {
        let number = match (pointer.storage, item) {
            (storage_kind::owned_integer, value::integer(number)) => number,
            (storage_kind::owned_byte, value::byte(byte)) => i64::from(byte),
            _ => return Err(error::invalid_state),
        };
        let address = self.pointer_address(pointer)?;
        self.cells[address] = number;
        Ok(())
    }

    fn byte_address(&self, buffer: handle, index: i64) -> Result<Option<usize>, error> {
        let descriptor = self.get(buffer, storage_kind::byte_buffer)?;
        Ok(usize::try_from(index)
            .ok()
            .filter(|index| *index < descriptor.length)
            .map(|index| descriptor.start + index))
    }

    pub(super) fn read_byte(&self, buffer: handle, index: i64) -> Result<i64, error> {
        Ok(self
            .byte_address(buffer, index)?
            .map_or(0, |address| self.cells[address]))
    }

    pub(super) fn write_byte(&mut self, buffer: handle, index: i64, byte: u8) -> Result<(), error> {
        if let Some(address) = self.byte_address(buffer, index)? {
            self.cells[address] = i64::from(byte);
        }
        Ok(())
    }

    pub(super) fn release(&mut self, base: handle) -> Result<(), error> {
        if base.offset != 0 {
            return Err(error::invalid_state);
        }
        let descriptor = self.get(base, base.storage)?;
        self.cells[descriptor.start..descriptor.start + descriptor.length].fill(0);
        self.descriptors[base.descriptor] = None;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn is_clear(&self) -> bool {
        self.count == 0
            && self.used == 0
            && self.descriptors.iter().all(Option::is_none)
            && self.cells.iter().all(|cell| *cell == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_bytes_use_typed_writes_and_scrub_every_released_cell() {
        let mut arena = arena::new();
        let base = arena.allocate(2, storage_kind::owned_byte).unwrap();
        let last = arena.pointer_add(base, 1).unwrap();
        let one_past = arena.pointer_add(last, 1).unwrap();
        assert_eq!(last.kind(), kind::pointer_byte);
        assert_eq!(arena.pointer_add(one_past, -1), Ok(last));
        assert_eq!(arena.read_pointer(one_past), Err(error::array_bounds));
        assert_eq!(arena.read_byte(last, 0), Err(error::invalid_state));
        arena.write_pointer(base, value::byte(128)).unwrap();
        arena.write_pointer(last, value::byte(255)).unwrap();
        assert_eq!(
            arena.write_pointer(last, value::integer(2)),
            Err(error::invalid_state)
        );
        assert_eq!(arena.read_pointer(base), Ok(128));
        assert_eq!(arena.read_pointer(last), Ok(255));
        arena.release(base).unwrap();
        assert_eq!(arena.read_pointer(last), Err(error::buffer_released));
        assert_eq!(&arena.cells[..2], &[0, 0]);
    }

    #[test]
    fn offset_handles_keep_identity_and_never_revive_after_release() {
        let mut arena = arena::new();
        let base = arena.allocate(2, storage_kind::owned_integer).unwrap();
        let interior = arena.pointer_add(base, 1).unwrap();
        let end = arena.pointer_add(interior, 1).unwrap();
        assert!(end.aliases(base));
        assert_eq!(arena.pointer_add(end, -1), Ok(interior));
        assert_eq!(arena.pointer_add(end, i64::MAX), Err(error::array_bounds));
        assert_eq!(arena.pointer_add(base, -1), Err(error::array_bounds));
        assert_eq!(arena.read_pointer(end), Err(error::array_bounds));

        arena
            .write_pointer(interior, value::integer(i64::MIN))
            .unwrap();
        assert_eq!(
            arena.write_pointer(end, value::integer(7)),
            Err(error::array_bounds)
        );
        assert_eq!(arena.read_pointer(interior), Ok(i64::MIN));
        assert_eq!(arena.release(interior), Err(error::invalid_state));
        arena.release(base).unwrap();
        assert_eq!(arena.read_pointer(interior), Err(error::buffer_released));
        assert_eq!(arena.pointer_add(end, -1), Err(error::buffer_released));

        let raw = arena.allocate(-1, storage_kind::byte_buffer).unwrap();
        assert!(!raw.aliases(base));
        assert_eq!(arena.read_byte(raw, 0), Ok(0));
        assert_eq!(arena.read_pointer(raw), Err(error::invalid_state));
        arena.write_byte(raw, 0, 255).unwrap();
        arena.write_byte(raw, 1, 17).unwrap();
        assert_eq!(arena.read_byte(raw, -1), Ok(0));
        assert_eq!(arena.read_byte(raw, 1), Ok(0));
        assert_eq!(arena.read_byte(raw, 0), Ok(255));
        arena.release(raw).unwrap();
        assert_eq!(arena.read_byte(raw, 0), Err(error::buffer_released));
        assert_eq!(arena.read_pointer(base), Err(error::buffer_released));
    }

    #[test]
    fn failed_reservations_preserve_live_cells_and_release_does_not_refund() {
        let mut arena = arena::new();
        let full = arena
            .allocate(maximum_memory_cells as i64, storage_kind::owned_integer)
            .unwrap();
        arena.write_pointer(full, value::integer(42)).unwrap();
        assert_eq!(
            arena.allocate(1, storage_kind::byte_buffer),
            Err(error::array_limit)
        );
        assert_eq!(arena.read_pointer(full), Ok(42));
        arena.release(full).unwrap();
        assert_eq!(
            arena.allocate(1, storage_kind::byte_buffer),
            Err(error::array_limit)
        );
        arena.clear();
        assert!(arena.is_clear());
        for _ in 0..maximum_memory_allocations {
            let handle = arena.allocate(1, storage_kind::byte_buffer).unwrap();
            arena.release(handle).unwrap();
        }
        assert_eq!(
            arena.allocate(1, storage_kind::owned_integer),
            Err(error::array_limit)
        );
    }
}
