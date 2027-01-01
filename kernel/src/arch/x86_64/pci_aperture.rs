//! ADR 0417. One exclusive bridge window and one Radeon BAR0 binding.
//! Only the resource owner can create this ledger. Neither the approval
//! nor a register observation is an application capability.
#![allow(dead_code)]

const mib: u64 = 1 << 20;
const physical_limit: u64 = 1 << 52;
const memory_enabled: u16 = 0x402;
const memory_disabled: u16 = 0x400;
// Vesper ADR 0026. The bridge owns the original, target and parent reservations.
// The remaining nine conditions must come from the independent device owner.
const reserved: i64 = 0x380;
const required: i64 = 0xfff ^ reserved;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct span {
    pub base: u64,
    pub bytes: u64,
}

impl span {
    fn end(self) -> Option<u64> {
        self.base
            .checked_add(self.bytes)
            .filter(|&end| self.base != 0 && self.bytes != 0 && end <= physical_limit)
    }
    fn intersects(self, other: Self) -> bool {
        match (self.end(), other.end()) {
            (Some(a), Some(b)) => self.base < b && other.base < a,
            _ => true,
        }
    }
    fn contains(self, child: Self) -> bool {
        matches!((self.end(),child.end()),(Some(end),Some(last)) if child.base>=self.base && last<=end)
    }
    fn encoding(self, sizes: u32) -> Option<u8> {
        if !self.bytes.is_power_of_two() || !self.base.is_multiple_of(self.bytes) {
            return None;
        }
        let value = self.bytes.trailing_zeros().checked_sub(20)?;
        (value < 28 && (sizes & (1 << value)) != 0).then_some(value as u8)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct binding {
    pub requester: u16,
    pub parent_id: u64,
    pub identity: u32,
    pub class_revision: u32,
    pub header: u8,
    pub subsystem: u32,
    pub sizes: u32,
    pub incarnation: i64,
    pub generation: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct observation {
    pub function: binding,
    pub guards: i64,
    pub prefetch64: bool,
    pub command: u16,
    pub programmed: u8,
    pub hardware_base: u64,
    pub assigned: span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct proposal {
    pub function: binding,
    pub original: span,
    pub target: span,
    pub required_bytes: u64,
    pub approval: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum action {
    disable_original,
    apply_target,
    enable_target,
    disable_target,
    restore_original,
    enable_original,
    seal_target,
    seal_original,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct authorization {
    pub request: proposal,
    pub parent: span,
}

/// Must keep the device, mapping and DMA exclusions across the entire
/// synchronous transaction. Compare the live observation again under the
/// same exclusion as the effect. An unacknowledged step is never retried.
pub(crate) trait device_owner {
    /// Consume the actual pending authorization, independently of the
    /// requested operation. Never mint or replenish it from the request.
    fn take_approval(&mut self) -> Option<authorization>;
    /// Drain prior effects, revalidate the same live lease and parent,
    /// and sample BAR0 of the single reference display. Fail on revocation,
    /// ambiguity, loss of exclusion or an unobservable completion.
    fn sample(&mut self, lease: authorization) -> Option<observation>;
    fn compare_and_apply(
        &mut self,
        expected: observation,
        operation: action,
        lease: authorization,
    ) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum outcome {
    committed,
    restored,
    refused,
    quarantined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum phase {
    initial,
    disabling,
    moving,
    enabling,
    reverting,
    returning,
    restarting,
    sealed(bool),
    unknown,
}

struct claim {
    request: proposal,
    original: observation,
    target: observation,
    frozen: Option<observation>,
    phase: phase,
    recovering: bool,
}

/// A retained claim is charged to this parent, even after the calling driver
/// disappears. A competing allocation must consult both windows.
pub(crate) struct bridge<'a> {
    parent: span,
    function: binding,
    assigned: span,
    others: &'a [span],
    watermark: i64,
    held: Option<claim>,
}

impl<'a> bridge<'a> {
    /// The trusted enumerator must supply the complete reserved map for this
    /// exclusive parent, with no unknown lengths or concurrent map edits.
    pub(crate) fn new(
        parent: span,
        function: binding,
        assigned: span,
        others: &'a [span],
    ) -> Option<Self> {
        if !parent.contains(assigned)
            || !(parent.base | parent.bytes).is_multiple_of(mib)
            || function.parent_id == 0
            || function.identity != 0x1586_1002
            || function.class_revision != 0x0380_00d1
            || function.subsystem != 0x8d01_103c
            || function.header & 0x7f != 0
            || function.generation <= 0
            || function.incarnation <= 0
            || function.sizes >> 28 != 0
            || assigned.encoding(function.sizes).is_none()
            || others.len() > 256
        {
            return None;
        }
        for (i, &other) in others.iter().enumerate() {
            if !parent.contains(other)
                || assigned.intersects(other)
                || others[..i].iter().any(|a| a.intersects(other))
            {
                return None;
            }
        }
        Some(Self {
            parent,
            function,
            assigned,
            others,
            watermark: 0,
            held: None,
        })
    }

    pub(crate) fn available(&self, region: span) -> bool {
        self.parent.contains(region)
            && !self.assigned.intersects(region)
            && !self.others.iter().any(|other| other.intersects(region))
            && !self
                .held
                .as_ref()
                .is_some_and(|c| c.request.target.intersects(region))
    }

    pub(crate) fn begin(&mut self, owner: &mut impl device_owner, request: proposal) -> bool {
        if self.held.is_some()
            || request.approval <= self.watermark
            || request.function != self.function
        {
            return false;
        }
        // Burn before inspecting the grant. Never make a refused approval reusable.
        self.watermark = request.approval;
        let lease = authorization {
            request,
            parent: self.parent,
        };
        if owner.take_approval() != Some(lease) {
            return false;
        }
        let target = request.target;
        if request.original != self.assigned
            || request.required_bytes <= self.assigned.bytes
            || request.required_bytes > target.bytes
            || !self.parent.contains(target)
            || (target.base != self.assigned.base && self.assigned.intersects(target))
            || self.others.iter().any(|o| o.intersects(target))
        {
            return false;
        }
        let sizes = self.function.sizes;
        let Some(code) = target.encoding(sizes) else {
            return false;
        };
        if (0..code).any(|n| sizes & (1 << n) != 0 && (mib << n) >= request.required_bytes) {
            return false;
        }
        let Some(original) = owner.sample(lease) else {
            return false;
        };
        if original.function != self.function
            || original.guards != required
            || !original.prefetch64
            || original.command != memory_enabled
            || original.assigned != self.assigned
            || original.hardware_base != self.assigned.base
            || Some(original.programmed) != self.assigned.encoding(sizes)
        {
            return false;
        }
        let target = observation {
            programmed: code,
            assigned: target,
            hardware_base: target.base,
            ..original
        };
        self.held = Some(claim {
            request,
            original,
            target,
            frozen: None,
            phase: phase::initial,
            recovering: false,
        });
        true
    }

    /// Address/length conversions are exact after 52-bit admission. No
    /// caller-controlled configuration word is accepted on the return path.
    pub(crate) fn word(&self, source: i64, index: i64) -> Option<i64> {
        let c = self.held.as_ref()?;
        if matches!(c.phase, phase::unknown | phase::sealed(_)) {
            return None;
        }
        let sample = match source {
            0 => c.original,
            1 => c.frozen?,
            _ => return None,
        };
        let f = sample.function;
        let p = c.request;
        let words = [
            i64::from(f.identity),
            i64::from(sample.command),
            i64::from(f.class_revision),
            i64::from(f.header) << 16,
            i64::from(f.subsystem),
            1,
            0,
            i64::from(f.sizes),
            i64::from(sample.programmed),
            sample.assigned.bytes as i64,
            i64::from(sample.prefetch64),
            p.required_bytes as i64,
            p.target.bytes as i64,
            p.target.base as i64,
            sample.assigned.base as i64,
            sample.hardware_base as i64,
            self.parent.base as i64,
            self.parent.bytes as i64,
            f.incarnation,
            f.generation,
            sample.guards | reserved,
            p.approval,
        ];
        words.get(usize::try_from(index).ok()?).copied()
    }

    pub(crate) fn step(
        &mut self,
        owner: &mut impl device_owner,
        id: i64,
        generation: i64,
        approval: i64,
    ) -> bool {
        let Some(c) = self.held.as_mut() else {
            return false;
        };
        if c.phase == phase::unknown
            || matches!(c.phase, phase::sealed(_))
            || generation != self.function.generation
            || approval != c.request.approval
            || (id == 0 && c.frozen.is_some())
            || (c.recovering && matches!(id, 1 | 2 | 3 | 7))
        {
            c.phase = phase::unknown;
            return false;
        }
        let lease = authorization {
            request: c.request,
            parent: self.parent,
        };
        let Some(live) = owner.sample(lease).filter(|s| c.permits(*s)) else {
            c.phase = phase::unknown;
            return false;
        };
        if id == 0 {
            c.frozen = Some(live);
            return true;
        }
        if c.frozen.take() != Some(live) {
            c.phase = phase::unknown;
            return false;
        }
        let Some((op, next)) = c.transition(id, live) else {
            c.phase = phase::unknown;
            return false;
        };
        c.phase = next;
        let acknowledged = owner.compare_and_apply(live, op, lease);
        c.recovering |= !acknowledged || matches!(id, 4..=6);
        if !acknowledged
            && matches!(
                next,
                phase::sealed(_) | phase::reverting | phase::returning | phase::restarting
            )
        {
            c.phase = phase::unknown;
        }
        acknowledged
    }

    pub(crate) fn finish(&mut self, owner: &mut impl device_owner, result: i32) -> outcome {
        let Some(c) = self.held.as_mut() else {
            return outcome::refused;
        };
        let state = core::mem::replace(&mut c.phase, phase::unknown);
        let (expected, outcome) = match (state, result) {
            (phase::sealed(true), 0x52420001) => (c.target, outcome::committed),
            (phase::sealed(false), 0x52420002) => (c.original, outcome::restored),
            (phase::initial, 0x52420003) => (c.original, outcome::refused),
            _ => return outcome::quarantined,
        };
        let lease = authorization {
            request: c.request,
            parent: self.parent,
        };
        if owner.sample(lease) != Some(expected) {
            return outcome::quarantined;
        }
        self.assigned = expected.assigned;
        self.held = None;
        outcome
    }
}

impl claim {
    fn permits(&self, live: observation) -> bool {
        let old = self.original;
        let new = self.target;
        let old_off = observation {
            command: memory_disabled,
            ..old
        };
        let new_off = observation {
            command: memory_disabled,
            ..new
        };
        match self.phase {
            phase::initial | phase::restarting => live == old,
            phase::disabling => live == old || live == old_off,
            phase::enabling => live == new || live == new_off,
            phase::reverting => live == new_off,
            phase::returning => live == old_off,
            // A partial update is recoverable only immediately after apply.
            phase::moving => {
                live.function == old.function
                    && live.prefetch64
                    && live.guards == required
                    && live.command == memory_disabled
                    && [old.programmed, new.programmed].contains(&live.programmed)
                    && [old.hardware_base, new.hardware_base].contains(&live.hardware_base)
                    && [old.assigned, new.assigned].contains(&live.assigned)
            }
            _ => false,
        }
    }
    fn transition(&self, id: i64, live: observation) -> Option<(action, phase)> {
        use action::*;
        use phase::*;
        let old_off = observation {
            command: memory_disabled,
            ..self.original
        };
        let new_off = observation {
            command: memory_disabled,
            ..self.target
        };
        match (id, self.phase) {
            (1, initial) if live == self.original => Some((disable_original, disabling)),
            (2, disabling) if live == old_off => Some((apply_target, moving)),
            (3, moving) if live == new_off => Some((enable_target, enabling)),
            (4, enabling) if live == self.target => Some((disable_target, reverting)),
            (5, moving | reverting | enabling)
                if live.command == memory_disabled && live != old_off =>
            {
                Some((restore_original, returning))
            }
            (6, disabling | moving | returning) if live == old_off => {
                Some((enable_original, restarting))
            }
            (7, enabling) if live == self.target => Some((seal_target, sealed(true))),
            (8, disabling | restarting) if live == self.original => {
                Some((seal_original, sealed(false)))
            }
            _ => None,
        }
    }
}

mod configuration;
#[cfg(any(test, feature = "radeon_owner_test"))]
mod fixture;
#[cfg(all(feature = "radeon_owner_test", target_os = "none"))]
mod guest;
#[cfg(all(feature = "radeon_owner_test", target_os = "none"))]
pub(crate) use guest::report;
#[cfg(test)]
mod tests;
