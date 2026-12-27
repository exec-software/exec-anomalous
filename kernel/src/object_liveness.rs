#![cfg_attr(not(test), allow(dead_code))]

//! Kernel-side exclusion for an exact immutable object version.
//!
//! The supervisor owns one table and its matching task table. It must supply
//! a fresh instance on replacement, account for every open, mapping and I/O
//! before use, and retain the table through settlement. Only the supervisor
//! registers provenance and protection. A task ID must come from the active
//! invocation, never its payload. Identity and liveness confer no permission.
//!
//! All views share the same pins. The storage service checks the chosen view,
//! retained roots, shared extents and authority separately, under its own
//! publication lock. No filename, contents, disk address or policy lives here.

use core::num::NonZeroU64;

use crate::identity::{next_generation, task_identity};
use crate::task::{task_error, task_state, task_table};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct object_version {
    pub(crate) store: NonZeroU64,
    pub(crate) object: NonZeroU64,
    pub(crate) version: NonZeroU64,
}

/// Origin can outlive a creating task. It never identifies a human account.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum object_owner {
    kernel,
    user(task_identity),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum object_error {
    duplicate,
    capacity_exhausted,
    generation_exhausted,
    untracked,
    protected,
    busy,
    stale,
    uncertain,
    task(task_error),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct object_observation {
    pub(crate) key: object_version,
    pub(crate) origin: object_owner,
    pub(crate) protected: bool,
    pins: usize,
    reserved_by: Option<task_identity>,
    instance: NonZeroU64,
    generation: NonZeroU64,
}

impl object_observation {
    pub(crate) const fn pin_count(self) -> usize {
        self.pins
    }

    pub(crate) const fn reserved(self) -> bool {
        self.reserved_by.is_some()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[must_use = "keep the pin until the corresponding dependency is withdrawn"]
pub(crate) struct object_pin {
    key: object_version,
    holder: object_owner,
    instance: NonZeroU64,
    generation: NonZeroU64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[must_use = "retain the reservation through uncertain publication"]
pub(crate) struct object_reservation(object_observation);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum object_outcome {
    retained,
    reclaimed,
    unknown,
}

/// Fixed supervisor budgets. Filling either table refuses new work. No
/// record is evicted, and a missing record never means zero references.
pub(crate) struct object_table<const OBJECTS: usize, const PINS: usize> {
    instance: NonZeroU64,
    sequence: u64,
    objects: [Option<object_observation>; OBJECTS],
    pins: [Option<object_pin>; PINS],
}

impl<const OBJECTS: usize, const PINS: usize> object_table<OBJECTS, PINS> {
    pub(crate) const fn new(instance: NonZeroU64) -> Self {
        Self {
            instance,
            sequence: 0,
            objects: [None; OBJECTS],
            pins: [None; PINS],
        }
    }

    pub(crate) fn register(
        &mut self,
        tasks: &task_table,
        key: object_version,
        origin: object_owner,
        protected: bool,
    ) -> Result<(), object_error> {
        if let object_owner::user(holder) = origin {
            let task = tasks.snapshot(holder).map_err(object_error::task)?;
            if task.state() != task_state::running {
                return Err(object_error::task(task_error::invalid_state));
            }
        }
        if self.objects.iter().flatten().any(|row| row.key == key) {
            return Err(object_error::duplicate);
        }
        let slot = self
            .objects
            .iter_mut()
            .find(|row| row.is_none())
            .ok_or(object_error::capacity_exhausted)?;
        let generation =
            next_generation(self.sequence).ok_or(object_error::generation_exhausted)?;
        self.sequence = generation.get();
        *slot = Some(object_observation {
            key,
            origin,
            protected,
            pins: 0,
            reserved_by: None,
            instance: self.instance,
            generation,
        });
        Ok(())
    }

    fn lookup(&self, key: object_version) -> Result<(usize, object_observation), object_error> {
        self.objects
            .iter()
            .copied()
            .enumerate()
            .find_map(|(slot, row)| row.filter(|row| row.key == key).map(|row| (slot, row)))
            .ok_or(object_error::untracked)
    }

    pub(crate) fn inspect(&self, key: object_version) -> Result<object_observation, object_error> {
        self.lookup(key).map(|(_, row)| row)
    }

    pub(crate) fn pin(
        &mut self,
        tasks: &mut task_table,
        holder: object_owner,
        key: object_version,
    ) -> Result<object_pin, object_error> {
        let (slot, mut row) = self.lookup(key)?;
        if row.reserved() {
            return Err(object_error::busy);
        }
        let free = self
            .pins
            .iter_mut()
            .find(|pin| pin.is_none())
            .ok_or(object_error::capacity_exhausted)?;
        let generation =
            next_generation(self.sequence).ok_or(object_error::generation_exhausted)?;
        if let object_owner::user(task) = holder {
            tasks
                .retain_object_lease(task)
                .map_err(object_error::task)?;
        }
        // A free pin slot bounds this increment. Acquiring a pin invalidates
        // any earlier idle observation, even after this pin is released.
        row.pins += 1;
        row.generation = generation;
        self.sequence = generation.get();
        self.objects[slot] = Some(row);
        let pin = object_pin {
            key,
            holder,
            instance: self.instance,
            generation,
        };
        *free = Some(pin);
        Ok(pin)
    }

    pub(crate) fn unpin(
        &mut self,
        tasks: &mut task_table,
        holder: object_owner,
        pin: object_pin,
    ) -> Result<(), object_error> {
        if pin.holder != holder {
            return Err(object_error::stale);
        }
        let (slot, mut row) = self.lookup(pin.key)?;
        let held = self
            .pins
            .iter_mut()
            .find(|entry| **entry == Some(pin))
            .ok_or(object_error::stale)?;
        row.pins = row.pins.checked_sub(1).ok_or(object_error::stale)?;
        if let object_owner::user(task) = holder {
            tasks
                .release_object_lease(task)
                .map_err(object_error::task)?;
        }
        *held = None;
        self.objects[slot] = Some(row);
        Ok(())
    }

    /// Compare the entire observation and close pin admission in one mutation.
    /// Keep this fence until the storage service has a definite outcome.
    pub(crate) fn reserve(
        &mut self,
        tasks: &mut task_table,
        service: task_identity,
        expected: object_observation,
    ) -> Result<object_reservation, object_error> {
        let (slot, mut row) = self.lookup(expected.key)?;
        if row != expected {
            return Err(object_error::stale);
        }
        if row.protected {
            return Err(object_error::protected);
        }
        if row.pin_count() != 0 || row.reserved() {
            return Err(object_error::busy);
        }
        let generation =
            next_generation(self.sequence).ok_or(object_error::generation_exhausted)?;
        tasks
            .retain_object_lease(service)
            .map_err(object_error::task)?;
        self.sequence = generation.get();
        row.generation = generation;
        row.reserved_by = Some(service);
        self.objects[slot] = Some(row);
        Ok(object_reservation(row))
    }

    /// Only the trusted supervisor reports a reconciled result, including
    /// after a service fault. Unknown outcomes keep the task and object reserved.
    /// Release paths never allocate a generation, even at counter exhaustion.
    pub(crate) fn settle(
        &mut self,
        tasks: &mut task_table,
        service: task_identity,
        reservation: object_reservation,
        outcome: object_outcome,
    ) -> Result<(), object_error> {
        let (slot, mut row) = self.lookup(reservation.0.key)?;
        if row != reservation.0 || row.reserved_by != Some(service) {
            return Err(object_error::stale);
        }
        let replacement = match outcome {
            object_outcome::unknown => return Err(object_error::uncertain),
            object_outcome::retained => {
                row.reserved_by = None;
                Some(row)
            }
            object_outcome::reclaimed => None,
        };
        tasks
            .release_object_lease(service)
            .map_err(object_error::task)?;
        self.objects[slot] = replacement;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
