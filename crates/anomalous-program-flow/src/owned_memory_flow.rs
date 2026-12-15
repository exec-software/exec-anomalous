//! Bounded frame-local ownership and reference checks for profile 42.

use super::{
    error, flow_state, kind, local_type, maximum_locals, maximum_owned_scopes,
    maximum_record_layouts, operation, validation_workspace,
};

const reference_signature_base: u8 = 138;
const _: () = assert!(reference_signature_base as usize + maximum_record_layouts <= 256);
const _: () = assert!(maximum_owned_scopes == 1 && maximum_locals <= 256);

pub(super) fn reference_nominal(value: &str) -> Option<&str> {
    value.strip_prefix("ref<")?.strip_suffix('>')
}

pub(super) const fn reference_signature(layout: u8) -> u8 {
    reference_signature_base + layout
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct memory_state {
    scope: Option<u16>,
    owner: Option<u8>,
    raw: bool,
}

impl memory_state {
    pub(super) const fn empty() -> Self {
        Self {
            scope: None,
            owner: None,
            raw: false,
        }
    }

    pub(super) const fn idle(&self) -> bool {
        self.scope.is_none() && !self.raw
    }

    pub(super) fn enter(&mut self, scope: u16) -> Result<(), error> {
        if self.scope.is_some() {
            return Err(error::syntax);
        }
        self.scope = Some(scope);
        Ok(())
    }

    pub(super) fn require_available_owner(&self) -> Result<(), error> {
        if self.scope.is_none() || self.owner.is_some() {
            return Err(error::syntax);
        }
        Ok(())
    }

    pub(super) fn bind(&mut self, index: usize) -> Result<(), error> {
        self.require_available_owner()?;
        self.owner = Some(index as u8);
        Ok(())
    }

    pub(super) fn owns(&self, index: usize) -> bool {
        self.owner.is_some_and(|owner| usize::from(owner) == index)
    }
}

impl flow_state {
    fn retire_handle(&mut self, handle: kind) -> Result<(), error> {
        if self.stack[..self.depth].contains(&handle) {
            return Err(error::syntax);
        }
        for local in &mut self.locals {
            if *local == Some(local_type::exact(handle)) {
                *local = None;
            }
        }
        Ok(())
    }

    pub(super) fn leave_owned_scope(&mut self) -> Result<(), error> {
        if self.memory.scope.is_none() {
            return Err(error::syntax);
        }
        self.retire_handle(kind::pointer_integer)?;
        self.memory.scope = None;
        self.memory.owner = None;
        Ok(())
    }

    pub(super) fn move_owned_local(&mut self, index: usize) -> Result<(), error> {
        if !self.memory.owns(index)
            || self.locals[index] != Some(local_type::exact(kind::pointer_integer))
        {
            return Err(error::syntax);
        }
        self.memory.owner = None;
        self.locals[index] = None;
        self.push(kind::pointer_integer)
    }

    pub(super) fn allocate_byte_buffer(&mut self) -> Result<(), error> {
        if self.memory.raw {
            return Err(error::syntax);
        }
        self.integer()?;
        self.memory.raw = true;
        self.push(kind::buffer_byte)
    }

    pub(super) fn free_byte_buffer(&mut self) -> Result<(), error> {
        if !self.memory.raw {
            return Err(error::syntax);
        }
        self.retire_handle(kind::buffer_byte)?;
        self.memory.raw = false;
        Ok(())
    }

    pub(super) fn pop_owned_pointer(&mut self) -> Result<(), error> {
        if self.memory.owner.is_none() || self.pop()? != kind::pointer_integer {
            return Err(error::syntax);
        }
        Ok(())
    }
}

impl validation_workspace<'_> {
    pub(super) fn validate_owned_memory(&self) -> Result<(), error> {
        let mut memory = false;
        let mut conflicts = false;
        for function in self.plan.functions() {
            for &signature in &function.signature_types[..function.parameter_count] {
                if let Some(layout) = signature.checked_sub(reference_signature_base) {
                    memory = true;
                    if self.plan.classes.is_class(layout) {
                        return Err(error::unsupported);
                    }
                }
            }
            let body = &self.plan.instructions[function.start..function.end];
            for (pc, instruction) in body.iter().enumerate() {
                let op = instruction.operation;
                match op {
                    operation::own_alloc | operation::own_move(_) => {
                        memory = true;
                        // Only a label can be a jump destination, so neither
                        // intermediate instruction can receive another edge.
                        let [store, bind] = body.get(pc + 1..pc + 3).ok_or(error::syntax)? else {
                            return Err(error::syntax);
                        };
                        if !matches!(
                            (store.operation, bind.operation),
                            (operation::store(local), operation::own_bind(owner)) if local == owner
                        ) {
                            return Err(error::syntax);
                        }
                    }
                    operation::own_bind(_) => {
                        if pc < 2
                            || !matches!(
                                body[pc - 2].operation,
                                operation::own_alloc | operation::own_move(_)
                            )
                        {
                            return Err(error::syntax);
                        }
                    }
                    operation::own_enter(_)
                    | operation::own_leave
                    | operation::pointer_add
                    | operation::pointer_read
                    | operation::pointer_write
                    | operation::byte_buffer_alloc
                    | operation::reference_local(_) => memory = true,
                    operation::buffer_alloc => conflicts = true,
                    op if op.is_typed_fault() => conflicts = true,
                    _ => {}
                }
            }
        }
        if memory && conflicts {
            return Err(error::unsupported);
        }
        Ok(())
    }
}
