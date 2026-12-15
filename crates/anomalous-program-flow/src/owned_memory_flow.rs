//! Bounded frame-local ownership and reference checks for profile 42.

use super::{
    error, flow_state, kind, local_type, maximum_functions, maximum_locals, maximum_owned_scopes,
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

    pub(super) const fn scope(&self) -> Option<u16> {
        self.scope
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

const fn is_owned_pointer(pointer: kind) -> bool {
    matches!(pointer, kind::pointer_integer | kind::pointer_byte)
}

impl flow_state {
    fn retire_handles(&mut self, matches: impl Fn(kind) -> bool) -> Result<(), error> {
        if self.stack[..self.depth].iter().copied().any(&matches) {
            return Err(error::syntax);
        }
        for local in &mut self.locals {
            if let Some(local_type::exact(value)) = *local
                && matches(value)
            {
                *local = None;
            }
        }
        Ok(())
    }

    fn discard_owned_scope(&mut self) -> Result<(), error> {
        self.retire_handles(is_owned_pointer)?;
        self.memory.scope = None;
        self.memory.owner = None;
        Ok(())
    }

    pub(super) fn leave_owned_scope(&mut self) -> Result<(), error> {
        let scope = self.memory.scope.ok_or(error::syntax)?;
        if self.faults.retains_scope(scope) {
            return Err(error::syntax);
        }
        self.discard_owned_scope()
    }

    pub(super) fn unwind_owned_scope(&mut self, retained: Option<u16>) -> Result<(), error> {
        if retained == self.memory.scope {
            // Entry identifies the scope. Its current owner and aliases stay live.
            return Ok(());
        }
        if retained.is_some() {
            return Err(error::syntax);
        }
        self.discard_owned_scope()
    }

    pub(super) fn owned_local_kind(&self, index: usize) -> Result<kind, error> {
        match self.locals[index] {
            Some(local_type::exact(pointer)) if is_owned_pointer(pointer) => Ok(pointer),
            _ => Err(error::syntax),
        }
    }

    pub(super) fn move_owned_local(&mut self, index: usize) -> Result<(), error> {
        if !self.memory.owns(index) {
            return Err(error::syntax);
        }
        let pointer = self.owned_local_kind(index)?;
        self.memory.owner = None;
        self.locals[index] = None;
        self.push(pointer)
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
        self.retire_handles(|value| value == kind::buffer_byte)?;
        self.memory.raw = false;
        Ok(())
    }

    pub(super) fn pop_owned_pointer(&mut self) -> Result<kind, error> {
        if self.memory.owner.is_none() {
            return Err(error::syntax);
        }
        let pointer = self.pop()?;
        if !is_owned_pointer(pointer) {
            return Err(error::syntax);
        }
        Ok(pointer)
    }
}

impl validation_workspace<'_> {
    pub(super) fn validate_owned_memory(
        &self,
        fault_ownership: bool,
        isolated_raw_buffers: bool,
    ) -> Result<(), error> {
        let mut memory = false;
        let mut raw_buffer = false;
        let mut legacy_buffer = false;
        let mut faults = false;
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
                    operation::own_alloc | operation::own_alloc_byte | operation::own_move(_) => {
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
                                operation::own_alloc
                                    | operation::own_alloc_byte
                                    | operation::own_move(_)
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
                    | operation::reference_local(_) => memory = true,
                    operation::byte_buffer_alloc => {
                        memory = true;
                        raw_buffer = true;
                    }
                    operation::buffer_alloc => legacy_buffer = true,
                    op if op.is_typed_fault() => faults = true,
                    _ => {}
                }
            }
        }
        if ((memory || faults) && legacy_buffer)
            || (faults && ((raw_buffer && !isolated_raw_buffers) || (memory && !fault_ownership)))
        {
            return Err(error::unsupported);
        }
        Ok(())
    }

    pub(super) fn validate_isolated_raw_buffers(&self) -> Result<(), error> {
        let functions = self.plan.functions();
        let instructions = self.plan.instructions();
        let mut raw_owners = [false; maximum_functions];
        let mut may_unwind = [false; maximum_functions];
        for (index, function) in functions.iter().enumerate() {
            for instruction in &instructions[function.start..function.end] {
                let op = instruction.operation;
                raw_owners[index] |= op == operation::byte_buffer_alloc;
                may_unwind[index] |= op.is_typed_fault()
                    || matches!(
                        op,
                        operation::call_local { .. } | operation::method_call { .. }
                    );
            }
        }
        if !raw_owners.contains(&true) {
            return Ok(());
        }

        // No raw owner may execute a typed fault or call into an unproved
        // dispatch path. Propagate the refusal through all checked direct
        // edges, including those in loops, recursion, and dead rows.
        loop {
            let mut changed = false;
            for (index, function) in functions.iter().enumerate() {
                if !may_unwind[index]
                    && instructions[function.start..function.end]
                        .iter()
                        .any(|instruction| match instruction.operation {
                            operation::call(target) | operation::parallel_map(target) => {
                                may_unwind[target]
                            }
                            _ => false,
                        })
                {
                    may_unwind[index] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        if raw_owners
            .iter()
            .zip(may_unwind)
            .any(|(raw, unwind)| *raw && unwind)
        {
            return Err(error::unsupported);
        }
        Ok(())
    }
}
