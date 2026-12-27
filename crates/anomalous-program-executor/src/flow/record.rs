//! Shared nominal records. Handles alias typed fields for one execution;
//! returning from a function does not reclaim or duplicate a record.

use super::{
    array_handle, enum_value, error, kind, maximum_record_fields, maximum_records, program,
    text_span, value,
};

fn array_field_kind(field: kind) -> bool {
    match field {
        kind::array_text | kind::array_record(_) => true,
        #[cfg(not(target_os = "none"))]
        kind::array_integer | kind::array_integer32 => true,
        _ => false,
    }
}

#[derive(Clone, Copy)]
pub(super) struct record_handle {
    descriptor: usize,
    // Allocation identity stays fixed when a copied handle takes another view.
    layout: u8,
    view: u8,
}

impl record_handle {
    pub(super) fn view(self) -> u8 {
        self.view
    }
}

/// Child records, arrays and computed text retain run-local handles.
/// Literal text keeps the immutable edition borrow. No field duplicates its backing.
#[derive(Clone, Copy)]
enum field_cell<'a> {
    integer(i64),
    boolean(bool),
    record(record_handle),
    text(&'a str),
    computed_text(text_span),
    array(array_handle),
    enumeration(enum_value<'a>),
    uninitialized,
}

#[derive(Clone, Copy)]
struct descriptor {
    start: usize,
    length: usize,
    layout: u8,
}

const descriptor_slots: usize = if cfg!(any(
    not(target_os = "none"),
    feature = "native_conversation_save"
)) {
    1024
} else {
    maximum_records
};

pub(super) struct record_arena<'a> {
    descriptors: [Option<descriptor>; descriptor_slots],
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    limit: usize,
    fields: [field_cell<'a>; maximum_record_fields],
    used: usize,
    count: usize,
}

impl<'a> record_arena<'a> {
    pub(super) const fn new() -> Self {
        Self {
            descriptors: [None; descriptor_slots],
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            limit: maximum_records,
            fields: [field_cell::integer(0); maximum_record_fields],
            used: 0,
            count: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.descriptors.fill(None);
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        {
            self.limit = maximum_records;
        }
        self.fields.fill(field_cell::integer(0));
        self.used = 0;
        self.count = 0;
    }

    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    pub(super) fn enable_conversation_save(&mut self) {
        self.limit = descriptor_slots;
    }

    pub(super) fn allocate(
        &mut self,
        program: &program<'_>,
        layout: u8,
    ) -> Result<record_handle, error> {
        let declaration = program
            .record_layouts()
            .get(usize::from(layout))
            .ok_or(error::invalid_state)?;
        let length = declaration.field_ids().len();
        if declaration.field_kinds().len() != length
            || declaration.field_kinds().iter().any(|field| match field {
                kind::integer | kind::boolean | kind::text => false,
                kind::record(child) | kind::array_record(child) => {
                    program.record_layouts().get(usize::from(*child)).is_none()
                }
                kind::enumeration(layout) => {
                    program.enum_layouts().get(usize::from(*layout)).is_none()
                }
                &field => !array_field_kind(field),
            })
        {
            return Err(error::invalid_state);
        }
        let end = self.used.checked_add(length).ok_or(error::record_limit)?;
        #[cfg(all(target_os = "none", not(feature = "native_conversation_save")))]
        let limit = maximum_records;
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        let limit = self.limit;
        if self.count == limit || end > maximum_record_fields {
            return Err(error::record_limit);
        }
        // Preflight the whole layout and both capacities before publication.
        // Missing i64 fields still read as zero. No integer sentinel can become
        // a nested handle, and no child is recursively allocated here.
        for (slot, field) in self.fields[self.used..end]
            .iter_mut()
            .zip(declaration.field_kinds())
        {
            *slot = if *field == kind::integer {
                field_cell::integer(0)
            } else {
                field_cell::uninitialized
            };
        }
        self.descriptors[self.count] = Some(descriptor {
            start: self.used,
            length,
            layout,
        });
        let handle = record_handle {
            descriptor: self.count,
            layout,
            view: layout,
        };
        self.used = end;
        self.count += 1;
        Ok(handle)
    }

    fn validate_handle(
        &self,
        program: &program<'_>,
        handle: record_handle,
    ) -> Result<descriptor, error> {
        let descriptor = self
            .descriptors
            .get(..self.count)
            .and_then(|items| items.get(handle.descriptor))
            .and_then(|item| *item)
            .ok_or(error::invalid_state)?;
        let declaration = program
            .record_layouts()
            .get(usize::from(handle.layout))
            .ok_or(error::invalid_state)?;
        if descriptor.layout != handle.layout
            || (handle.view != handle.layout
                && !program.class_assignable(handle.view, handle.layout))
            || descriptor.length != declaration.field_ids().len()
            || descriptor
                .start
                .checked_add(descriptor.length)
                .is_none_or(|end| end > self.used)
        {
            return Err(error::invalid_state);
        }
        Ok(descriptor)
    }

    #[cfg(not(target_os = "none"))]
    pub(super) fn validate_exact(
        &self,
        program: &program<'_>,
        handle: record_handle,
        layout: u8,
    ) -> Result<(), error> {
        if handle.view != layout || handle.layout != layout {
            return Err(error::invalid_state);
        }
        self.validate_handle(program, handle)?;
        Ok(())
    }

    pub(super) fn upcast(
        &self,
        program: &program<'_>,
        handle: record_handle,
        view: u8,
    ) -> Result<record_handle, error> {
        self.validate_handle(program, handle)?;
        if !program.class_assignable(view, handle.view) {
            return Err(error::invalid_state);
        }
        Ok(record_handle { view, ..handle })
    }

    pub(super) fn resolve_method(
        &self,
        program: &program<'_>,
        handle: record_handle,
        static_layout: u8,
        slot: u8,
    ) -> Result<(usize, record_handle), error> {
        let allocation = self.validate_handle(program, handle)?;
        if handle.view != static_layout {
            return Err(error::invalid_state);
        }
        let target = program
            .method_target(static_layout, slot, allocation.layout)
            .ok_or(error::invalid_state)?;
        if !program.class_assignable(target.receiver_layout, allocation.layout) {
            return Err(error::invalid_state);
        }
        // Only the callee receives this implementation's view of the object.
        Ok((
            target.function,
            record_handle {
                view: target.receiver_layout,
                ..handle
            },
        ))
    }

    fn address(
        &self,
        program: &program<'_>,
        handle: record_handle,
        field: u8,
    ) -> Result<(usize, kind), error> {
        let descriptor = self.validate_handle(program, handle)?;
        let declaration = &program.record_layouts()[usize::from(handle.layout)];
        let offset = declaration
            .field_ids()
            .iter()
            .position(|declared| *declared == field)
            .ok_or(error::invalid_state)?;
        let expected = *declaration
            .field_kinds()
            .get(offset)
            .ok_or(error::invalid_state)?;
        if handle.view != handle.layout
            && program
                .record_layouts()
                .get(usize::from(handle.view))
                .and_then(|view| view.field_kind(field))
                != Some(expected)
        {
            return Err(error::invalid_state);
        }
        Ok((descriptor.start + offset, expected))
    }

    pub(super) fn get(
        &self,
        program: &program<'_>,
        handle: record_handle,
        field: u8,
    ) -> Result<value<'a>, error> {
        let (address, expected) = self.address(program, handle, field)?;
        match (self.fields[address], expected) {
            (field_cell::integer(number), kind::integer) => Ok(value::integer(number)),
            (field_cell::boolean(flag), kind::boolean) => Ok(value::boolean(flag)),
            (field_cell::record(child), kind::record(layout)) if child.view == layout => {
                self.validate_handle(program, child)?;
                Ok(value::record(child))
            }
            (field_cell::text(escaped), kind::text) => Ok(value::text(escaped)),
            (field_cell::computed_text(span), kind::text) => Ok(value::computed_text(span)),
            (field_cell::array(handle), field)
                if array_field_kind(field) && handle.kind() == field =>
            {
                Ok(value::array(handle))
            }
            (field_cell::enumeration(item), kind::enumeration(layout))
                if item.layout() == layout =>
            {
                item.validate(program)?;
                Ok(value::enumeration(item))
            }
            (
                field_cell::uninitialized,
                kind::record(_) | kind::text | kind::boolean | kind::enumeration(_),
            ) => Err(error::record_uninitialized),
            (field_cell::uninitialized, field) if array_field_kind(field) => {
                Err(error::record_uninitialized)
            }
            _ => Err(error::invalid_state),
        }
    }

    pub(super) fn set(
        &mut self,
        program: &program<'_>,
        handle: record_handle,
        field: u8,
        item: value<'a>,
    ) -> Result<(), error> {
        let (address, expected) = self.address(program, handle, field)?;
        let cell = match (item, expected) {
            (value::integer(number), kind::integer) => field_cell::integer(number),
            (value::boolean(flag), kind::boolean) => field_cell::boolean(flag),
            (value::record(child), kind::record(layout)) if child.view == layout => {
                self.validate_handle(program, child)?;
                field_cell::record(child)
            }
            (value::text(escaped), kind::text) => field_cell::text(escaped),
            (value::computed_text(span), kind::text) => field_cell::computed_text(span),
            (value::array(handle), field) if array_field_kind(field) && handle.kind() == field => {
                field_cell::array(handle)
            }
            (value::enumeration(item), kind::enumeration(layout)) if item.layout() == layout => {
                item.validate(program)?;
                field_cell::enumeration(item)
            }
            _ => return Err(error::invalid_state),
        };
        // Validate the exact field type and any child identity before mutation.
        self.fields[address] = cell;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn is_clear(&self) -> bool {
        self.used == 0
            && self.count == 0
            && self.descriptors.iter().all(Option::is_none)
            && self
                .fields
                .iter()
                .all(|cell| matches!(cell, field_cell::integer(0)))
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use anomalous_program_flow::{nested_records, validation_workspace};
    use anomalous_program_manifest::maximum_image_bytes;
    use std::{boxed::Box, vec};

    #[cfg(not(target_os = "none"))]
    #[test]
    fn conversation_save_record_capacity_is_local_to_one_execution() {
        std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let source = b"# NIL Textual Module\nmodule records\n# Struct definitions\nstruct parent\n child: child\nend struct\nstruct child\n number: i64\nend struct\n@ai_context(\"Check per-execution record limits\")\n# declaration_line 1\nfunction main -> i64:\nPUSH_CONST 0\nRET\nend function\n";
                let mut validation = Box::new(validation_workspace::new());
                let mut image = vec![0; maximum_image_bytes];
                let size = nested_records::encode(source, &mut image, &mut validation).unwrap();
                let admitted = nested_records::admit(&image[..size], 0, &mut validation).unwrap();
                let mut arena = record_arena::new();
                for limit in [maximum_records, descriptor_slots, maximum_records] {
                    if limit == descriptor_slots {
                        arena.enable_conversation_save();
                    }
                    for _ in 0..limit {
                        arena.allocate(admitted.program(), 1).unwrap();
                    }
                    assert!(matches!(
                        arena.allocate(admitted.program(), 1),
                        Err(error::record_limit)
                    ));
                    assert_eq!((arena.count, arena.used), (limit, limit));
                    arena.clear();
                    assert!(arena.is_clear());
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn invalid_children_and_receivers_cannot_mutate_a_nested_field() {
        std::thread::scope(|scope| {
            std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn_scoped(scope, || {
                let source = b"# NIL Textual Module\nmodule arena\n# Struct definitions\nstruct parent\n child: child\nend struct\nstruct child\n number: i64\nend struct\nstruct other\n number: i64\nend struct\n@ai_context(\"Check private handle defenses\")\n# declaration_line 1\nfunction main -> i64:\nPUSH_CONST 0\nRET\nend function\n";
                let mut validation = Box::new(validation_workspace::new());
                let mut image = vec![0; maximum_image_bytes];
                let size = nested_records::encode(source, &mut image, &mut validation).unwrap();
                let admitted = nested_records::admit(&image[..size], 0, &mut validation).unwrap();
                let program = admitted.program();
                let mut arena = Box::new(record_arena::new());
                let parent = arena.allocate(program, 0).unwrap();
                let child = arena.allocate(program, 1).unwrap();
                let other = arena.allocate(program, 2).unwrap();
                let child_field = program.record_layouts()[0].field_ids()[0];
                let number_field = program.record_layouts()[1].field_ids()[0];
                for invalid in [value::integer(0), value::record(other), value::record(record_handle { descriptor: maximum_records, ..child }), value::record(record_handle { layout: 2, ..child }), value::boolean(false)] {
                    assert_eq!(arena.set(program, parent, child_field, invalid), Err(error::invalid_state));
                    assert!(matches!(arena.get(program, parent, child_field), Err(error::record_uninitialized)));
                }
                arena.set(program, child, number_field, value::integer(42)).unwrap();
                arena.set(program, parent, child_field, value::record(child)).unwrap();
                let value::record(alias) = arena.get(program, parent, child_field).unwrap() else { panic!("missing child") };
                assert_eq!(alias.descriptor, child.descriptor);
                assert!(matches!(arena.get(program, alias, number_field), Ok(value::integer(42))));
                assert_eq!(arena.set(program, child, number_field, value::record(parent)), Err(error::invalid_state));
                assert!(matches!(arena.get(program, child, number_field), Ok(value::integer(42))));
                assert_eq!(arena.set(program, parent, u8::MAX, value::record(child)), Err(error::invalid_state));
                let invalid_owner = record_handle { descriptor: parent.descriptor, ..child };
                assert_eq!(arena.set(program, invalid_owner, child_field, value::record(child)), Err(error::invalid_state));
                assert!(matches!(arena.get(program, invalid_owner, child_field), Err(error::invalid_state)));
                let before = (arena.count, arena.used);
                assert!(matches!(arena.allocate(program, u8::MAX), Err(error::invalid_state)));
                assert_eq!((arena.count, arena.used), before);
                arena.clear();
                assert!(arena.is_clear());
                assert!(matches!(arena.get(program, parent, child_field), Err(error::invalid_state)));
            }).unwrap().join().unwrap();
        });
    }
}
