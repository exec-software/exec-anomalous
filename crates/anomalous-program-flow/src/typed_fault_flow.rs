//! Fixed validation metadata for the explicit typed-fault profile.

use super::{
    error, flow_state, kind, maximum_fault_regions, maximum_fault_slots, maximum_instructions,
    operation, parse_profile, validation_workspace,
};

impl operation {
    pub(super) const fn is_typed_fault(self) -> bool {
        matches!(
            self,
            Self::fault_enter { .. }
                | Self::fault_leave(_)
                | Self::fault_raise(_)
                | Self::fault_save(_)
                | Self::fault_match { .. }
                | Self::fault_bind { .. }
                | Self::fault_drop(_)
                | Self::fault_resume(_)
                | Self::fault_rethrow(_)
        )
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct region {
    id: u16,
    floor: u16,
    saved: u16,
    owned_scope: Option<u16>,
}

impl region {
    const empty: Self = Self {
        id: 0,
        floor: 0,
        saved: 0,
        owned_scope: None,
    };
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct fault_state {
    regions: [region; maximum_fault_regions],
    depth: usize,
    saved: u16,
    pending: bool,
}

impl fault_state {
    pub(super) const fn empty() -> Self {
        Self {
            regions: [region::empty; maximum_fault_regions],
            depth: 0,
            saved: 0,
            pending: false,
        }
    }

    pub(super) const fn floor(&self) -> usize {
        if self.depth == 0 {
            0
        } else {
            self.regions[self.depth - 1].floor as usize
        }
    }

    pub(super) const fn pending(&self) -> bool {
        self.pending
    }

    pub(super) const fn has_region(&self) -> bool {
        self.depth != 0
    }

    pub(super) const fn clean(&self) -> bool {
        self.depth == 0 && self.saved == 0 && !self.pending
    }

    pub(super) fn retains_scope(&self, scope: u16) -> bool {
        self.regions[..self.depth]
            .iter()
            .any(|region| region.owned_scope == Some(scope))
    }

    pub(super) fn enter(
        &mut self,
        id: u16,
        floor: usize,
        owned_scope: Option<u16>,
    ) -> Result<(), error> {
        let floor = u16::try_from(floor).map_err(|_| error::limit)?;
        if self.regions[..self.depth]
            .iter()
            .any(|region| region.id == id)
        {
            return Err(error::syntax);
        }
        let slot = self.regions.get_mut(self.depth).ok_or(error::limit)?;
        *slot = region {
            id,
            floor,
            saved: self.saved,
            owned_scope,
        };
        self.depth += 1;
        Ok(())
    }

    pub(super) fn leave(&mut self, id: u16) -> Result<(), error> {
        if self.depth == 0 || self.regions[self.depth - 1].id != id {
            return Err(error::syntax);
        }
        self.depth -= 1;
        self.regions[self.depth] = region::empty;
        Ok(())
    }

    pub(super) fn save(&mut self, slot: u8) -> Result<(), error> {
        let bit = 1 << slot;
        if !self.pending || self.saved & bit != 0 {
            return Err(error::syntax);
        }
        self.saved |= bit;
        self.pending = false;
        Ok(())
    }

    pub(super) fn require_saved(&self, slot: u8) -> Result<(), error> {
        if self.saved & (1 << slot) == 0 {
            return Err(error::syntax);
        }
        Ok(())
    }

    pub(super) fn drop(&mut self, slot: u8) -> Result<(), error> {
        self.require_saved(slot)?;
        self.saved &= !(1 << slot);
        Ok(())
    }
}

pub(super) struct fault_validation<'a> {
    region_names: [&'a str; maximum_instructions],
    landings: [bool; maximum_instructions],
    slots: [&'a str; maximum_fault_slots],
    slot_count: usize,
    saved_slots: u16,
}

impl<'a> fault_validation<'a> {
    pub(super) const fn new() -> Self {
        Self {
            region_names: [""; maximum_instructions],
            landings: [false; maximum_instructions],
            slots: [""; maximum_fault_slots],
            slot_count: 0,
            saved_slots: 0,
        }
    }

    pub(super) fn reset(&mut self) {
        self.region_names.fill("");
        self.landings.fill(false);
        self.reset_slots();
    }

    pub(super) fn reset_slots(&mut self) {
        self.slot_count = 0;
        self.saved_slots = 0;
    }

    pub(super) fn region(&mut self, pc: usize, name: &'a str) {
        self.region_names[pc] = name;
    }

    pub(super) const fn is_landing(&self, pc: usize) -> bool {
        self.landings[pc]
    }

    pub(super) fn slot(
        &mut self,
        name: &'a str,
        profile: parse_profile,
        save: bool,
    ) -> Result<u8, error> {
        super::local_identifier(name, profile)?;
        let slot = if let Some(slot) = self.slots[..self.slot_count]
            .iter()
            .position(|slot| *slot == name)
        {
            slot
        } else {
            let slot = self.slot_count;
            *self.slots.get_mut(slot).ok_or(error::limit)? = name;
            self.slot_count += 1;
            slot
        };
        if save {
            self.saved_slots |= 1 << slot;
        }
        Ok(slot as u8)
    }

    pub(super) fn require_declared_slots(&self) -> Result<(), error> {
        let used = ((1u32 << self.slot_count) - 1) as u16;
        if self.saved_slots != used {
            return Err(error::syntax);
        }
        Ok(())
    }
}

impl validation_workspace<'_> {
    pub(super) fn validate_fault_buffer_separation(&self) -> Result<(), error> {
        let mut faults = false;
        let mut buffers = false;
        for instruction in self.plan.instructions() {
            match instruction.operation {
                operation::buffer_alloc | operation::buffer_free => buffers = true,
                op if op.is_typed_fault() => faults = true,
                _ => {}
            }
            if faults && buffers {
                return Err(error::unsupported);
            }
        }
        Ok(())
    }

    pub(super) fn fault_layout(&self, name: &str) -> Result<u8, error> {
        super::record_identifier(name)?;
        let layout = self.record_index(name)?;
        if self.plan.classes.is_class(layout) {
            return Err(error::unsupported);
        }
        Ok(layout)
    }

    pub(super) fn resolve_fault_regions(&mut self, owner: usize) -> Result<(), error> {
        let function = &self.plan.functions[owner];
        for pc in function.start..function.end {
            match self.plan.instructions[pc].operation {
                operation::fault_enter { region, .. } => {
                    let name = self.faults.region_names[pc];
                    if (function.start..pc).any(|prior| {
                        self.faults.region_names[prior] == name
                            && matches!(
                                self.plan.instructions[prior].operation,
                                operation::fault_enter { .. }
                            )
                    }) {
                        return Err(error::syntax);
                    }
                    let (landing, _) = self.references[pc];
                    let label = self.labels[..self.label_count]
                        .iter()
                        .find(|label| label.name == landing && label.owner == owner)
                        .ok_or(error::syntax)?;
                    if label.target == function.start
                        || label.target + 1 >= function.end
                        || !matches!(
                            self.plan.instructions[label.target + 1].operation,
                            operation::fault_save(_)
                        )
                    {
                        return Err(error::syntax);
                    }
                    self.faults.landings[label.target] = true;
                    self.plan.instructions[pc].operation = operation::fault_enter {
                        region,
                        landing: label.target,
                    };
                }
                operation::fault_leave(_) => {
                    let name = self.faults.region_names[pc];
                    let enter = (function.start..function.end)
                        .find(|&candidate| {
                            self.faults.region_names[candidate] == name
                                && matches!(
                                    self.plan.instructions[candidate].operation,
                                    operation::fault_enter { .. }
                                )
                        })
                        .ok_or(error::syntax)?;
                    self.plan.instructions[pc].operation = operation::fault_leave(enter as u16);
                }
                _ => {}
            }
        }
        for pc in function.start..function.end {
            if matches!(
                self.plan.instructions[pc].operation,
                operation::fault_save(_)
            ) && (pc == function.start || !self.faults.is_landing(pc - 1))
            {
                return Err(error::syntax);
            }
        }
        Ok(())
    }

    pub(super) fn normalize_fault_bool_argument(&mut self, start: usize, pc: usize, target: usize) {
        if pc == start {
            return;
        }
        let operation::integer(literal @ (0 | 1)) = self.plan.instructions[pc - 1].operation else {
            return;
        };
        let callee = &self.plan.functions[target];
        if callee.parameter_kinds() != [kind::boolean] || callee.end - callee.start < 4 {
            return;
        }
        let prologue = &self.plan.instructions[callee.start..callee.start + 4];
        if let operation::store(index) = prologue[0].operation
            && callee.local_names[index] == callee.parameter_names[0]
            && prologue[1].operation == operation::load(index)
            && prologue[2].operation == operation::scalar_cast(super::scalar_cast::boolean)
            && prologue[3].operation == operation::store(index)
        {
            // A direct jump must land on a label. This immediate literal
            // therefore feeds this exact boolean-normalizing call on every path.
            self.plan.instructions[pc - 1].operation = operation::fault_bool_argument(literal != 0);
        }
    }

    pub(super) fn fault_edge(
        &mut self,
        mut state: flow_state,
        profile: parse_profile,
    ) -> Result<(), error> {
        if !state.faults.has_region() {
            return Ok(());
        }
        let region = state.faults.regions[state.faults.depth - 1];
        let floor = usize::from(region.floor);
        if state.depth < floor || state.faults.saved & region.saved != region.saved {
            return Err(error::syntax);
        }
        let operation::fault_enter { landing, .. } =
            self.plan.instructions[usize::from(region.id)].operation
        else {
            return Err(error::syntax);
        };
        state.faults.leave(region.id)?;
        state.depth = floor;
        state.unwind_owned_scope(region.owned_scope)?;
        state.faults.saved = region.saved;
        state.faults.pending = true;
        self.enqueue(landing, &state, profile)
    }
}
