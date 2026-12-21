//! Typed arrays and indexed buffers in a fixed arena. A handle names a
//! descriptor rather than an offset, so aliases survive array growth.

#[cfg(not(target_os = "none"))]
use super::record_handle;
use super::{error, kind, maximum_array_elements, maximum_arrays, value, value_kind};

#[derive(Clone, Copy)]
pub(super) struct array_handle {
    descriptor: usize,
    storage: storage_kind,
}

impl array_handle {
    pub(super) fn kind(self) -> kind {
        match self.storage {
            storage_kind::integer_array => kind::array_integer,
            #[cfg(not(target_os = "none"))]
            storage_kind::integer32_array => kind::array_integer32,
            storage_kind::text_array => kind::array_text,
            storage_kind::record_array(layout) => kind::array_record(layout),
            storage_kind::integer_buffer => kind::buffer_integer,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum storage_kind {
    integer_array,
    #[cfg(not(target_os = "none"))]
    integer32_array,
    text_array,
    record_array(u8),
    integer_buffer,
}

impl storage_kind {
    fn for_array(element: kind) -> Result<Self, error> {
        match element {
            kind::integer => Ok(Self::integer_array),
            kind::text => Ok(Self::text_array),
            kind::record(layout) => Ok(Self::record_array(layout)),
            _ => Err(error::invalid_state),
        }
    }
}

#[derive(Clone, Copy)]
struct descriptor {
    start: usize,
    length: usize,
    storage: storage_kind,
}

impl descriptor {
    fn address(self, index: i64) -> Option<usize> {
        let index = usize::try_from(index).ok()?;
        (index < self.length).then(|| self.start + index)
    }
}

#[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
const descriptor_slots: usize = 2048;
#[cfg(all(
    target_os = "none",
    feature = "native_desktop_preferences",
    not(feature = "native_conversation_save")
))]
const descriptor_slots: usize = super::maximum_desktop_arrays;
const element_slots: usize = if cfg!(any(
    not(target_os = "none"),
    feature = "native_conversation_save"
)) {
    4608
} else {
    maximum_array_elements
};
#[cfg(all(target_os = "none", not(feature = "native_desktop_preferences")))]
const descriptor_slots: usize = maximum_arrays;

pub(super) struct array_arena<'a> {
    descriptors: [Option<descriptor>; descriptor_slots],
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    descriptor_limit: usize,
    elements: [value<'a>; element_slots],
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    element_limit: usize,
    used: usize,
    count: usize,
}

impl<'a> array_arena<'a> {
    pub(super) const fn new() -> Self {
        Self {
            descriptors: [None; descriptor_slots],
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            descriptor_limit: maximum_arrays,
            elements: [value::integer(0); element_slots],
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            element_limit: maximum_array_elements,
            used: 0,
            count: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.descriptors.fill(None);
        self.elements.fill(value::integer(0));
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        {
            self.element_limit = maximum_array_elements;
        }
        self.used = 0;
        self.count = 0;
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        {
            self.descriptor_limit = maximum_arrays;
        }
    }

    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    pub(super) fn use_preference_capacity(&mut self) {
        self.descriptor_limit = super::maximum_desktop_arrays;
    }

    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    pub(super) fn enable_conversation_save(&mut self) {
        self.descriptor_limit = descriptor_slots;
        self.element_limit = element_slots;
    }

    pub(super) fn allocate(
        &mut self,
        items: &[value<'a>],
        element: kind,
    ) -> Result<array_handle, error> {
        self.allocate_storage(items, element, storage_kind::for_array(element)?)
    }

    #[cfg(not(target_os = "none"))]
    pub(super) fn allocate_i32(&mut self, items: &[value<'a>]) -> Result<array_handle, error> {
        self.allocate_storage(items, kind::integer, storage_kind::integer32_array)
    }

    fn allocate_storage(
        &mut self,
        items: &[value<'a>],
        element: kind,
        storage: storage_kind,
    ) -> Result<array_handle, error> {
        if items.iter().any(|item| value_kind(*item) != element) {
            return Err(error::invalid_state);
        }
        let start = self.used;
        let handle = self.reserve(items.len(), storage)?;
        let cells = &mut self.elements[start..self.used];
        cells.copy_from_slice(items);
        #[cfg(not(target_os = "none"))]
        if storage == storage_kind::integer32_array {
            for cell in cells {
                if let value::integer(number) = cell {
                    *number = i64::from(*number as i32);
                }
            }
        }
        Ok(handle)
    }

    pub(super) fn allocate_buffer(&mut self, count: i64) -> Result<array_handle, error> {
        let length = usize::try_from(count.max(1)).map_err(|_| error::array_limit)?;
        let start = self.used;
        let handle = self.reserve(length, storage_kind::integer_buffer)?;
        self.elements[start..self.used].fill(value::integer(0));
        Ok(handle)
    }

    #[cfg(not(target_os = "none"))]
    pub(super) fn stage_integer_map(
        &mut self,
        source: array_handle,
    ) -> Result<(array_handle, i64), error> {
        if source.storage != storage_kind::integer_array {
            return Err(error::invalid_state);
        }
        let length = self.descriptor(source)?.length;
        let start = self.used;
        let result = self.reserve(length, storage_kind::integer_array)?;
        self.elements[start..self.used].fill(value::integer(0));
        Ok((result, length as i64))
    }

    fn end_after(&self, charge: usize) -> Result<usize, error> {
        #[cfg(all(target_os = "none", not(feature = "native_conversation_save")))]
        let limit = maximum_array_elements;
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        let limit = self.element_limit;
        self.used
            .checked_add(charge)
            .filter(|end| *end <= limit)
            .ok_or(error::array_limit)
    }

    fn reserve(&mut self, length: usize, storage: storage_kind) -> Result<array_handle, error> {
        let end = self.end_after(length)?;
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        let limit = self.descriptor_limit;
        #[cfg(all(target_os = "none", not(feature = "native_desktop_preferences")))]
        let limit = maximum_arrays;
        if self.count >= limit {
            return Err(error::array_limit);
        }
        self.descriptors[self.count] = Some(descriptor {
            start: self.used,
            length,
            storage,
        });
        let handle = array_handle {
            descriptor: self.count,
            storage,
        };
        self.used = end;
        self.count += 1;
        Ok(handle)
    }

    fn descriptor(&self, handle: array_handle) -> Result<descriptor, error> {
        let slot = self
            .descriptors
            .get(..self.count)
            .and_then(|descriptors| descriptors.get(handle.descriptor))
            .ok_or(error::invalid_state)?;
        let result = slot.ok_or(match handle.storage {
            storage_kind::integer_buffer => error::buffer_released,
            _ => error::invalid_state,
        })?;
        if result.storage != handle.storage
            || result
                .start
                .checked_add(result.length)
                .is_none_or(|end| end > self.used)
        {
            return Err(error::invalid_state);
        }
        Ok(result)
    }

    pub(super) fn length(&self, handle: array_handle) -> Result<i64, error> {
        if handle.storage == storage_kind::integer_buffer {
            return Err(error::invalid_state);
        }
        i64::try_from(self.descriptor(handle)?.length).map_err(|_| error::invalid_state)
    }

    pub(super) fn get(&self, handle: array_handle, index: i64) -> Result<value<'a>, error> {
        let descriptor = self.descriptor(handle)?;
        if let Some(address) = descriptor.address(index) {
            return Ok(self.elements[address]);
        }
        // Scalar storage preserves the pinned edition's default bounds behavior.
        // A nominal read needs a live record handle.
        match descriptor.storage {
            storage_kind::integer_array | storage_kind::integer_buffer => Ok(value::integer(0)),
            #[cfg(not(target_os = "none"))]
            storage_kind::integer32_array => Ok(value::integer(0)),
            storage_kind::text_array => Ok(value::text("")),
            storage_kind::record_array(_) => Err(error::array_bounds),
        }
    }

    pub(super) fn set(
        &mut self,
        handle: array_handle,
        index: i64,
        number: i64,
    ) -> Result<(), error> {
        let number = match handle.storage {
            storage_kind::integer_array | storage_kind::integer_buffer => number,
            #[cfg(not(target_os = "none"))]
            storage_kind::integer32_array => i64::from(number as i32),
            _ => return Err(error::invalid_state),
        };
        if let Some(address) = self.descriptor(handle)?.address(index) {
            self.elements[address] = value::integer(number);
        }
        Ok(())
    }

    #[cfg(not(target_os = "none"))]
    pub(super) fn set_record(
        &mut self,
        handle: array_handle,
        index: i64,
        item: record_handle,
    ) -> Result<(), error> {
        if handle.storage != storage_kind::record_array(item.view()) {
            return Err(error::invalid_state);
        }
        // The SDK array__set builtin ignores out-of-range writes. The vector
        // helpers impose their own logical bounds before issuing the call.
        if let Some(address) = self.descriptor(handle)?.address(index) {
            self.elements[address] = value::record(item);
        }
        Ok(())
    }

    pub(super) fn append(
        &mut self,
        handle: array_handle,
        item: value<'a>,
        element: kind,
    ) -> Result<(), error> {
        if handle.storage != storage_kind::for_array(element)? || value_kind(item) != element {
            return Err(error::invalid_state);
        }
        let mut descriptor = self.descriptor(handle)?;
        let old_end = descriptor.start + descriptor.length;
        let at_tail = old_end == self.used;
        let charge = if at_tail { 1 } else { descriptor.length + 1 };
        let end = self.end_after(charge)?;
        // Moving an extent charges every new cell. Keep the descriptor identity
        // and finish the capacity check before modifying either extent.
        if !at_tail {
            let (committed, available) = self.elements.split_at_mut(self.used);
            let old = &mut committed[descriptor.start..old_end];
            available[..descriptor.length].copy_from_slice(old);
            old.fill(value::integer(0));
            descriptor.start = self.used;
        }
        self.elements[end - 1] = item;
        descriptor.length += 1;
        self.descriptors[handle.descriptor] = Some(descriptor);
        self.used = end;
        Ok(())
    }

    pub(super) fn release(&mut self, handle: array_handle) -> Result<(), error> {
        if handle.storage != storage_kind::integer_buffer {
            return Err(error::invalid_state);
        }
        let descriptor = self.descriptor(handle)?;
        self.elements[descriptor.start..descriptor.start + descriptor.length]
            .fill(value::integer(0));
        // A tombstone revokes every alias. Keep the descriptor and cell
        // charges for the whole execution so stale handles cannot revive.
        self.descriptors[handle.descriptor] = None;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn is_clear(&self) -> bool {
        self.used == 0
            && self.count == 0
            && self.descriptors.iter().all(Option::is_none)
            && self
                .elements
                .iter()
                .all(|item| matches!(item, value::integer(0)))
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::flow::{record_arena, text::text_arena};
    use anomalous_program_flow::{nested_records, validation_workspace};
    use anomalous_program_manifest::maximum_image_bytes;
    use std::{boxed::Box, vec};

    #[cfg(not(target_os = "none"))]
    #[test]
    fn i32_array_aliases_read_signed_low_words_without_widening_the_handle() {
        let mut arena = array_arena::new();
        let wide = arena
            .allocate(&[value::integer(i64::MAX)], kind::integer)
            .unwrap();
        assert!(matches!(
            arena.allocate_i32(&[value::integer(7), value::boolean(true)]),
            Err(error::invalid_state)
        ));
        assert_eq!((arena.used, arena.count), (1, 1));
        let narrow = arena
            .allocate_i32(&[
                value::integer(i64::MAX),
                value::integer(1i64 << 31),
                value::integer((1i64 << 32) + 9),
            ])
            .unwrap();
        let alias = narrow;
        assert_eq!(wide.kind(), kind::array_integer);
        assert_eq!(narrow.kind(), kind::array_integer32);
        assert_eq!(arena.length(alias), Ok(3));
        assert_eq!(number(&arena, alias, 0), -1);
        assert_eq!(number(&arena, alias, 1), i64::from(i32::MIN));
        assert_eq!(number(&arena, alias, 2), 9);

        let wrong_storage = array_handle {
            storage: storage_kind::integer_array,
            ..narrow
        };
        assert_eq!(arena.set(wrong_storage, 0, 21), Err(error::invalid_state));
        assert_eq!(number(&arena, alias, 0), -1);
        arena.set(narrow, 0, (1i64 << 32) + 11).unwrap();
        arena.set(alias, 1, i64::MIN).unwrap();
        arena.set(alias, 2, -(1i64 << 32) - 4).unwrap();
        arena.set(alias, -1, 67).unwrap();
        arena.set(alias, 3, 67).unwrap();
        assert_eq!(number(&arena, alias, 0), 11);
        assert_eq!(number(&arena, narrow, 1), 0);
        assert_eq!(number(&arena, narrow, 2), -4);
        assert_eq!(number(&arena, narrow, 3), 0);
        assert_eq!(number(&arena, wide, 0), i64::MAX);
        assert_eq!(
            arena.append(narrow, value::integer(4), kind::integer),
            Err(error::invalid_state)
        );
        assert_eq!((arena.used, arena.count), (4, 2));
    }

    fn number(arena: &array_arena<'_>, handle: array_handle, index: i64) -> i64 {
        let value::integer(number) = arena.get(handle, index).unwrap() else {
            panic!("expected integer cell");
        };
        number
    }

    #[test]
    fn relocated_array_preserves_aliases_and_scrubs_old_cells() {
        let mut arena = array_arena::new();
        let first = arena
            .allocate(&[value::integer(17)], kind::integer)
            .unwrap();
        let alias = first;
        let neighbor = arena
            .allocate(&[value::integer(91)], kind::integer)
            .unwrap();
        arena
            .append(first, value::integer(23), kind::integer)
            .unwrap();
        assert_eq!(arena.length(alias), Ok(2));
        assert_eq!(number(&arena, alias, 0), 17);
        assert_eq!(number(&arena, alias, 1), 23);
        assert_eq!(number(&arena, neighbor, 0), 91);
        assert!(matches!(arena.elements[0], value::integer(0)));
        assert_eq!(arena.used, 4);

        arena.set(alias, 1, 42).unwrap();
        arena
            .append(first, value::integer(9), kind::integer)
            .unwrap();
        assert_eq!(arena.used, 5);
        assert_eq!(number(&arena, first, 1), 42);
        assert_eq!(number(&arena, first, 2), 9);
    }

    #[test]
    fn failed_growth_keeps_descriptor_values_and_capacity() {
        let mut arena = array_arena::new();
        let array = arena
            .allocate(&[value::integer(42), value::integer(73)], kind::integer)
            .unwrap();
        let buffer = arena.allocate_buffer(1020).unwrap();
        // There is room to append two tail cells, but moving this extent
        // needs three cells and cannot consume any of the remaining capacity.
        assert_eq!(
            arena.append(array, value::integer(11), kind::integer),
            Err(error::array_limit)
        );
        assert_eq!(arena.used, 1022);
        assert_eq!(arena.length(array), Ok(2));
        assert_eq!(number(&arena, array, 1), 73);
        assert_eq!(number(&arena, buffer, 0), 0);
        let tail = arena.allocate(&[value::integer(7)], kind::integer).unwrap();
        assert_eq!(arena.append(tail, value::integer(8), kind::integer), Ok(()));
        assert_eq!(
            arena.append(tail, value::integer(9), kind::integer),
            Err(error::array_limit)
        );
        assert_eq!(number(&arena, tail, 1), 8);
    }

    #[test]
    fn relocated_text_array_retains_aliases_and_computed_text() {
        let mut arena = array_arena::new();
        let mut text = text_arena::new();
        let original = text
            .concatenate(value::text("root"), value::text("🌱"))
            .unwrap();
        let first = arena
            .allocate(&[value::computed_text(original)], kind::text)
            .unwrap();
        let alias = first;
        let neighbor = arena
            .allocate(&[value::text("neighbor")], kind::text)
            .unwrap();
        let appended = text
            .concatenate(value::text("snow"), value::text("❄"))
            .unwrap();
        arena
            .append(first, value::computed_text(appended), kind::text)
            .unwrap();
        assert_eq!(arena.length(alias), Ok(2));
        assert_eq!(arena.used, 4);
        assert!(matches!(arena.elements[0], value::integer(0)));
        assert!(matches!(
            arena.get(neighbor, 0),
            Ok(value::text("neighbor"))
        ));
        assert_eq!(
            text.equal(arena.get(alias, 0).unwrap(), value::text("root🌱")),
            Ok(true)
        );
        assert_eq!(
            text.equal(arena.get(alias, 1).unwrap(), value::text("snow❄")),
            Ok(true)
        );

        arena
            .append(alias, value::text("tail"), kind::text)
            .unwrap();
        assert_eq!(arena.used, 5);
        assert!(matches!(arena.get(first, 2), Ok(value::text("tail"))));
        assert!(matches!(arena.get(first, 3), Ok(value::text(""))));
    }

    #[test]
    fn rejected_text_append_keeps_values_and_capacity() {
        let mut arena = array_arena::new();
        let array = arena
            .allocate(&[value::text("first"), value::text("second")], kind::text)
            .unwrap();
        let integer = arena
            .allocate(&[value::integer(17)], kind::integer)
            .unwrap();
        let buffer = arena
            .allocate_buffer((maximum_array_elements - 5) as i64)
            .unwrap();
        assert_eq!(
            arena.append(array, value::text("wrong operation"), kind::integer),
            Err(error::invalid_state)
        );
        assert_eq!(
            arena.append(array, value::integer(21), kind::text),
            Err(error::invalid_state)
        );
        for target in [integer, buffer] {
            assert_eq!(
                arena.append(target, value::text("wrong array"), kind::text),
                Err(error::invalid_state)
            );
        }
        assert_eq!(
            arena.append(array, value::text("needs three cells"), kind::text),
            Err(error::array_limit)
        );
        assert_eq!(arena.length(array), Ok(2));
        assert!(matches!(arena.get(array, 0), Ok(value::text("first"))));
        assert!(matches!(arena.get(array, 1), Ok(value::text("second"))));
        assert_eq!(number(&arena, integer, 0), 17);
        assert_eq!(number(&arena, buffer, 0), 0);
        assert_eq!(arena.used, maximum_array_elements - 2);

        let tail = arena.allocate(&[value::text("tail")], kind::text).unwrap();
        assert_eq!(
            arena.append(tail, value::text("last cell"), kind::text),
            Ok(())
        );
        assert_eq!(
            arena.append(tail, value::text("overflow"), kind::text),
            Err(error::array_limit)
        );
        assert_eq!(arena.length(tail), Ok(2));
        assert!(matches!(arena.get(tail, 1), Ok(value::text("last cell"))));
    }

    #[test]
    fn nominal_record_arrays_preserve_handle_identity_and_reject_invalid_mutations() {
        std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let source = br#"# NIL Textual Module
module arena
# Struct definitions
struct event
    number: i64
end struct
struct other
    number: i64
end struct
@ai_context("Check nominal record storage")
# declaration_line 1
function main -> i64:
    PUSH_CONST 0
    RET
end function
"#;
                let mut validation = Box::new(validation_workspace::new());
                let mut image = vec![0; maximum_image_bytes];
                let size = nested_records::encode(source, &mut image, &mut validation).unwrap();
                let admitted = nested_records::admit(&image[..size], 0, &mut validation).unwrap();
                let program = admitted.program();
                let mut records = record_arena::new();
                let first = records.allocate(program, 0).unwrap();
                let second = records.allocate(program, 0).unwrap();
                let wrong_layout = records.allocate(program, 1).unwrap();
                let number_field = program.record_layouts()[0].field_ids()[0];
                let mut arrays = array_arena::new();
                let element = kind::record(0);
                assert!(matches!(
                    arrays.allocate(&[value::record(wrong_layout)], element),
                    Err(error::invalid_state)
                ));
                assert!(arrays.is_clear());
                let batch = arrays.allocate(&[value::record(first)], element).unwrap();
                let alias = batch;
                assert_eq!(batch.kind(), kind::array_record(0));
                let neighbor = arrays
                    .allocate(&[value::integer(17)], kind::integer)
                    .unwrap();
                assert_eq!(
                    arrays.append(batch, value::record(wrong_layout), element),
                    Err(error::invalid_state)
                );
                arrays
                    .append(batch, value::record(second), element)
                    .unwrap();
                assert_eq!(arrays.length(alias), Ok(2));
                assert_eq!(number(&arrays, neighbor, 0), 17);
                let value::record(delivered) = arrays.get(alias, 0).unwrap() else {
                    panic!("expected the original event handle");
                };
                records
                    .set(program, delivered, number_field, value::integer(42))
                    .unwrap();
                assert!(matches!(
                    records.get(program, first, number_field),
                    Ok(value::integer(42))
                ));
                assert_eq!(arrays.set(batch, 0, 9), Err(error::invalid_state));
                #[cfg(not(target_os = "none"))]
                {
                    records
                        .set(program, second, number_field, value::integer(91))
                        .unwrap();
                    assert_eq!(
                        arrays.set_record(batch, 0, wrong_layout),
                        Err(error::invalid_state)
                    );
                    let value::record(unchanged) = arrays.get(alias, 0).unwrap() else {
                        panic!("expected the original record");
                    };
                    assert!(matches!(
                        records.get(program, unchanged, number_field),
                        Ok(value::integer(42))
                    ));
                    arrays.set_record(batch, 0, second).unwrap();
                    for index in [-1, 2, i64::MAX] {
                        arrays.set_record(batch, index, first).unwrap();
                    }
                    let value::record(updated) = arrays.get(alias, 0).unwrap() else {
                        panic!("expected a replacement record");
                    };
                    assert!(matches!(
                        records.get(program, updated, number_field),
                        Ok(value::integer(91))
                    ));
                    records
                        .set(program, updated, number_field, value::integer(114))
                        .unwrap();
                    assert!(matches!(
                        records.get(program, second, number_field),
                        Ok(value::integer(114))
                    ));
                    assert!(matches!(
                        records.get(program, first, number_field),
                        Ok(value::integer(42))
                    ));
                }
                for index in [-1, 2, i64::MAX] {
                    assert!(matches!(arrays.get(alias, index), Err(error::array_bounds)));
                }
                arrays
                    .allocate_buffer((maximum_array_elements - 6) as i64)
                    .unwrap();
                assert_eq!(
                    arrays.append(batch, value::record(first), element),
                    Err(error::array_limit)
                );
                assert_eq!(arrays.length(alias), Ok(2));
                assert_eq!(arrays.used, maximum_array_elements - 2);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn release_scrubs_and_revokes_aliases_without_refunding_capacity() {
        let mut arena = array_arena::new();
        let buffer = arena.allocate_buffer(1023).unwrap();
        let alias = buffer;
        arena.set(alias, 1022, 42).unwrap();
        arena.release(buffer).unwrap();
        assert!(matches!(arena.elements[1022], value::integer(0)));
        assert!(matches!(arena.get(alias, 0), Err(error::buffer_released)));
        assert_eq!(arena.set(alias, -1, 55), Err(error::buffer_released));
        assert_eq!(arena.release(alias), Err(error::buffer_released));
        assert!(matches!(arena.allocate_buffer(2), Err(error::array_limit)));

        let fresh = arena.allocate_buffer(0).unwrap();
        assert_ne!(fresh.descriptor, alias.descriptor);
        assert_eq!(number(&arena, fresh, 0), 0);
        arena.set(fresh, 0, 9).unwrap();
        arena.set(fresh, 1, 3).unwrap();
        assert_eq!(number(&arena, fresh, 0), 9);
        assert_eq!(number(&arena, fresh, 1), 0);
        arena.clear();
        assert!(arena.is_clear());
    }

    #[cfg(not(target_os = "none"))]
    #[test]
    fn preference_descriptor_capacity_is_local_to_one_execution() {
        let mut arrays = array_arena::new();
        for limit in [
            maximum_arrays,
            super::super::maximum_desktop_arrays,
            descriptor_slots,
            maximum_arrays,
        ] {
            if limit == descriptor_slots {
                arrays.enable_conversation_save();
            } else if limit == super::super::maximum_desktop_arrays {
                arrays.use_preference_capacity();
            }
            for _ in 0..limit {
                arrays.allocate(&[], kind::text).unwrap();
            }
            assert!(matches!(
                arrays.allocate(&[], kind::text),
                Err(error::array_limit)
            ));
            assert_eq!(arrays.used, 0);
            arrays.clear();
            assert!(arrays.is_clear());
        }
    }

    #[cfg(not(target_os = "none"))]
    #[test]
    fn conversation_save_element_capacity_is_local_to_one_execution() {
        let mut arrays = array_arena::new();
        for limit in [
            maximum_array_elements,
            element_slots,
            maximum_array_elements,
        ] {
            if limit == element_slots {
                arrays.enable_conversation_save();
            }
            arrays.allocate_buffer(limit as i64).unwrap();
            assert!(matches!(arrays.allocate_buffer(1), Err(error::array_limit)));
            assert_eq!((arrays.count, arrays.used), (1, limit));
            arrays.clear();
            assert!(arrays.is_clear());
        }
    }

    #[test]
    fn arrays_and_released_buffers_share_descriptor_budget() {
        let mut arena = array_arena::new();
        for _ in 0..maximum_arrays - 1 {
            let buffer = arena.allocate_buffer(i64::MIN).unwrap();
            arena.release(buffer).unwrap();
        }
        let empty = arena.allocate(&[], kind::integer).unwrap();
        assert!(matches!(arena.allocate_buffer(1), Err(error::array_limit)));
        assert!(matches!(
            arena.allocate(&[], kind::integer),
            Err(error::array_limit)
        ));
        arena
            .append(empty, value::integer(42), kind::integer)
            .unwrap();
        assert_eq!(number(&arena, empty, 0), 42);
    }
}
