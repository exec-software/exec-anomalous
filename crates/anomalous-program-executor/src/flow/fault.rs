//! Run-local fault regions and saved nominal payloads owned by one frame.

use super::{error, record_handle};
use anomalous_program_flow::{maximum_fault_regions, maximum_fault_slots};

const _: () = assert!(maximum_fault_slots <= u32::BITS as usize);

#[derive(Clone, Copy)]
pub(super) struct payload {
    pub(super) record: record_handle,
    pub(super) line: usize,
}

#[derive(Clone, Copy)]
pub(super) struct region {
    id: u16,
    pub(super) landing: usize,
    pub(super) height: usize,
    pub(super) owned_scope: Option<u16>,
    saved_slots: u32,
}

#[derive(Clone, Copy)]
pub(super) struct frame_state {
    regions: [Option<region>; maximum_fault_regions],
    region_count: usize,
    saved: [Option<payload>; maximum_fault_slots],
}

impl frame_state {
    pub(super) const fn new() -> Self {
        Self {
            regions: [None; maximum_fault_regions],
            region_count: 0,
            saved: [None; maximum_fault_slots],
        }
    }

    pub(super) fn idle(&self) -> bool {
        self.region_count == 0 && self.saved.iter().all(Option::is_none)
    }

    pub(super) fn top(&self) -> Option<region> {
        self.region_count
            .checked_sub(1)
            .and_then(|index| self.regions[index])
    }

    fn saved_slots(&self) -> u32 {
        let mut slots = 0;
        for (index, payload) in self.saved.iter().enumerate() {
            if payload.is_some() {
                slots |= 1 << index;
            }
        }
        slots
    }

    pub(super) fn enter(
        &mut self,
        id: u16,
        landing: usize,
        height: usize,
        owned_scope: Option<u16>,
    ) -> Result<(), error> {
        if self.region_count == maximum_fault_regions
            || self.regions[..self.region_count]
                .iter()
                .flatten()
                .any(|region| region.id == id)
        {
            return Err(error::invalid_state);
        }
        self.regions[self.region_count] = Some(region {
            id,
            landing,
            height,
            owned_scope,
            saved_slots: self.saved_slots(),
        });
        self.region_count += 1;
        Ok(())
    }

    pub(super) fn retains_scope(&self, scope: u16) -> bool {
        self.regions[..self.region_count]
            .iter()
            .flatten()
            .any(|region| region.owned_scope == Some(scope))
    }

    pub(super) fn leave(&mut self, id: u16) -> Result<(), error> {
        if self.top().is_none_or(|region| region.id != id) {
            return Err(error::invalid_state);
        }
        self.region_count -= 1;
        self.regions[self.region_count] = None;
        Ok(())
    }

    pub(super) fn save(&mut self, slot: u8, fault: payload) -> Result<(), error> {
        let saved = self
            .saved
            .get_mut(usize::from(slot))
            .ok_or(error::invalid_state)?;
        if saved.is_some() {
            return Err(error::invalid_state);
        }
        *saved = Some(fault);
        Ok(())
    }

    pub(super) fn saved(&self, slot: u8) -> Result<payload, error> {
        self.saved
            .get(usize::from(slot))
            .and_then(|item| *item)
            .ok_or(error::invalid_state)
    }

    pub(super) fn take(&mut self, slot: u8) -> Result<payload, error> {
        self.saved
            .get_mut(usize::from(slot))
            .and_then(Option::take)
            .ok_or(error::invalid_state)
    }

    pub(super) fn unwind(&mut self, target: region) -> Result<(), error> {
        // Saved slots already live at ENTER belong to the enclosing handler.
        // The landing block sees those slots and the newly pending fault.
        if self.saved_slots() & target.saved_slots != target.saved_slots {
            return Err(error::invalid_state);
        }
        self.leave(target.id)?;
        for (index, payload) in self.saved.iter_mut().enumerate() {
            if target.saved_slots & (1 << index) == 0 {
                *payload = None;
            }
        }
        Ok(())
    }
}
