//! ADR 0407. Lower one already approved BAR0 transaction to verified
//! configuration effects. No PCI mechanism, general writer or userspace ABI.

use super::{
    action, authorization, device_owner, memory_disabled, memory_enabled, observation,
    physical_limit, required, span,
};

#[cfg(any(test, feature = "radeon_owner_test"))]
mod tests;
#[cfg(any(test, feature = "radeon_owner_test"))]
pub(super) type simulated = adapter<tests::registers>;
#[cfg(any(test, feature = "radeon_owner_test"))]
#[derive(Clone, Copy)]
pub(super) enum fault {
    none,
    lost_size,
    missing_drain,
}

/// Read from the independent parent, device exclusion and resource ledger.
/// Neither the proposed length nor the programmed size is an assignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ownership {
    pub lease: authorization,
    pub guards: i64,
    pub assigned: span,
    pub sealed: Option<span>,
}

/// The endpoint has no general-purpose write operation. Command accesses
/// are 16-bit so the adjacent write-one-to-clear status is never written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum effect {
    command(u16),
    bar_low(u32),
    bar_high(u32),
    size {
        control: u16,
        before: u32,
        after: u32,
    },
    assign(span),
    seal(span),
}

/// An exclusive owner pinned to one endpoint. Every call must be bounded.
/// drain completes prior writes and checks the same parent and exclusion
/// lease. compare must recheck the binding, guards, fresh register state
/// and expected resource under that same exclusion before a single change.
/// Failure may mean the change took effect. Never publish on a seal alone.
pub(super) trait endpoint {
    fn take(&mut self) -> Option<authorization>;
    fn drain(&mut self) -> Option<ownership>;
    fn read(&mut self, requester: u16, offset: u16) -> Option<u32>;
    fn compare(&mut self, expected: snapshot, change: effect) -> bool;
}

const size_mask: u32 = 0x1f00;
const bar_flags: u32 = 0xc;

// Preserve all extended links, both entry descriptors and the other
// endpoint BARs. The sole mutable control field is BAR0's size encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct layout {
    conventional: [u32; 48],
    links: [[u32; 32]; 2],
    descriptors: [u32; 4],
    other_bars: [u32; 4],
    control: u16,
    fixed: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct snapshot {
    map: layout,
    pub owner: ownership,
    pub live: observation,
}

pub(super) fn inspect(bus: &mut impl endpoint, lease: authorization) -> Option<snapshot> {
    let owner = bus.drain()?;
    let f = lease.request.function;
    if owner.lease != lease || owner.guards != required {
        return None;
    }
    let mut read = |offset: u16| {
        if offset & 3 != 0 || offset > 0xffc {
            return None;
        }
        bus.read(f.requester, offset).filter(|&v| v != u32::MAX)
    };
    let command = read(4)?;
    let low = read(0x10)?;
    let high = read(0x14)?;
    if read(0)? != f.identity
        || read(8)? != f.class_revision
        || (read(12)? >> 16) as u8 != f.header
        || read(0x2c)? != f.subsystem
        || command & (1 << 20) == 0
        || !matches!(command as u16, memory_enabled | memory_disabled)
        || low & 15 != bar_flags
        || high >= (physical_limit >> 32) as u32
    {
        return None;
    }
    // Check the conventional capability chain on every observation.
    let mut pointer = read(0x34)? as u8;
    let mut seen = 0u64;
    let mut conventional = [0u32; 48];
    let mut express = false;
    let mut msix = false;
    while pointer != 0 {
        let bit = 1u64 << (pointer >> 2);
        if pointer < 0x40 || seen & bit != 0 {
            return None;
        }
        seen |= bit;
        let header = read(u16::from(pointer))?;
        let id = header as u8;
        if (id == 0x10 && core::mem::replace(&mut express, true))
            || (id == 0x11 && core::mem::replace(&mut msix, true))
        {
            return None;
        }
        // Require Express capability version 2 and endpoint type 0. Pin the
        // whole Express header, including the interrupt message number.
        // Other capabilities can have volatile control/status above bit 15.
        conventional[usize::from((pointer - 0x40) >> 2)] = if id == 0x10 {
            if (header >> 16) & 0xff != 0x02 {
                return None;
            }
            header
        } else {
            0x10000 | (header & 0xffff)
        };
        pointer = (header >> 8) as u8;
    }
    if !express {
        return None;
    }

    let mut map = layout {
        conventional,
        links: [[0; 32]; 2],
        descriptors: [0; 4],
        other_bars: [read(0x18)?, read(0x1c)?, read(0x20)?, read(0x24)?],
        control: 0,
        fixed: 0,
    };
    let mut offsets = [0u16; 64];
    let mut at = 0x100;
    let mut rebar = None;
    for i in 0..offsets.len() {
        if at < 0x100 || offsets[..i].contains(&at) {
            return None;
        }
        let header = read(at)?;
        let id = header as u16;
        let version = (header >> 16) & 15;
        if id == 0xffff || version == 0 {
            return None;
        }
        if id == 0x15 && (version != 1 || rebar.replace(at).is_some()) {
            return None;
        }
        offsets[i] = at;
        map.links[i / 32][i % 32] = header;
        at = (header >> 20) as u16;
        if at == 0 {
            break;
        }
    }
    // Refuse a list that did not terminate inside the fixed budget.
    if at != 0 {
        return None;
    }
    let start = rebar?;
    let limit = offsets
        .into_iter()
        .filter(|&v| v > start)
        .min()
        .unwrap_or(0x1000);
    if start + 12 > limit {
        return None;
    }
    let first = read(start + 8)?;
    let count = ((first >> 5) & 7) as u16;
    if !(1..=2).contains(&count) || start + 4 + 8 * count > limit {
        return None;
    }
    let mut programmed = None;
    for i in 0..count {
        let offset = start + 4 + 8 * i;
        let sizes = read(offset)?;
        let ctrl = if i == 0 { first } else { read(offset + 4)? };
        let encoding = ((ctrl & size_mask) >> 8) as u8;
        if sizes & 15 != 0
            || ctrl & !0x1fe7 != 0
            || (i != 0 && ctrl & 0xe0 != 0)
            || (sizes >> 4) & (1 << encoding) == 0
        {
            return None;
        }
        let index = usize::from(i * 2);
        map.descriptors[index] = sizes;
        match ctrl & 7 {
            0 if sizes >> 4 == f.sizes && programmed.is_none() => {
                programmed = Some(encoding);
                map.control = offset + 4;
                map.fixed = ctrl & !size_mask;
                map.descriptors[index + 1] = map.fixed;
            }
            2 if map.other_bars[0] & 15 == bar_flags => {
                let sibling = span {
                    base: u64::from(map.other_bars[1]) << 32 | u64::from(map.other_bars[0] & !15),
                    bytes: 1u64 << (20 + encoding),
                };
                if !sibling.base.is_multiple_of(sibling.bytes)
                    || sibling.intersects(lease.request.original)
                    || sibling.intersects(lease.request.target)
                {
                    return None;
                }
                map.descriptors[index + 1] = ctrl;
            }
            _ => return None,
        }
    }
    Some(snapshot {
        map,
        owner,
        live: observation {
            function: f,
            guards: owner.guards,
            prefetch64: true,
            command: command as u16,
            programmed: programmed?,
            hardware_base: u64::from(high) << 32 | u64::from(low & !15),
            assigned: owner.assigned,
        },
    })
}

pub(super) struct adapter<B> {
    bus: B,
    lease: Option<authorization>,
    pinned: Option<layout>,
    sealed: Option<span>,
    retired: bool,
}

impl<B: endpoint> adapter<B> {
    pub(super) fn from_endpoint(bus: B) -> Self {
        Self {
            bus,
            lease: None,
            pinned: None,
            sealed: None,
            retired: false,
        }
    }

    fn capture(&mut self, lease: authorization) -> Option<snapshot> {
        if self.retired || self.lease != Some(lease) {
            return None;
        }
        // Fail closed on a missing fence, an inconsistent pair, a changed
        // capability offset or a lost control binding. No later retry.
        self.retired = true;
        let first = inspect(&mut self.bus, lease)?;
        if first != inspect(&mut self.bus, lease)?
            || self.bus.drain()? != first.owner
            || first.owner.sealed != self.sealed
            || *self.pinned.get_or_insert(first.map) != first.map
        {
            return None;
        }
        self.retired = false;
        Some(first)
    }

    // Verify every individual effect before the next one. A missing reply
    // stops this operation immediately. Only the bridge may request recovery
    // after a new, drained snapshot of a recognized state.
    fn change(&mut self, mut s: snapshot, change: effect) -> Option<snapshot> {
        if !self.bus.compare(s, change) {
            if matches!(change, effect::seal(_)) {
                self.retired = true;
            }
            return None;
        }
        let before = s.live;
        match change {
            effect::command(v) => s.live.command = v,
            effect::size { after, .. } => s.live.programmed = ((after & size_mask) >> 8) as u8,
            effect::bar_low(v) => {
                s.live.hardware_base = (s.live.hardware_base & !0xffff_ffff) | u64::from(v & !15)
            }
            effect::bar_high(v) => {
                s.live.hardware_base = u64::from(v) << 32 | (s.live.hardware_base & 0xffff_ffff)
            }
            effect::assign(v) => {
                s.owner.assigned = v;
                s.live.assigned = v;
            }
            effect::seal(v) => {
                self.sealed = Some(v);
                s.owner.sealed = Some(v);
            }
        }
        let drained = self.capture(s.owner.lease)?;
        if drained == s {
            return Some(s);
        }
        // A known no-op can be recovered. A third state after an
        // acknowledged and drained write is contradictory even if it
        // disappears before the next driver-requested sample.
        if drained.live != before {
            self.retired = true;
        }
        None
    }

    fn control(&mut self, s: snapshot, code: u8) -> Option<snapshot> {
        if s.live.programmed == code {
            return Some(s);
        }
        self.change(
            s,
            effect::size {
                control: s.map.control,
                before: s.map.fixed | (u32::from(s.live.programmed) << 8),
                after: s.map.fixed | (u32::from(code) << 8),
            },
        )
    }

    fn move_disabled(&mut self, mut s: snapshot, to: span) -> Option<()> {
        if s.live.command != memory_disabled {
            return None;
        }
        let code = to.encoding(s.live.function.sizes)?;
        // Both bases satisfy the smaller alignment. Move at that size to
        // avoid silently truncating a base during a size change. A torn
        // two-dword address is never sufficient to enable memory decode.
        if code < s.live.programmed {
            s = self.control(s, code)?;
        }
        if s.live.hardware_base >> 32 != to.base >> 32 {
            s = self.change(s, effect::bar_high((to.base >> 32) as u32))?;
        }
        if s.live.hardware_base as u32 != to.base as u32 {
            s = self.change(s, effect::bar_low(to.base as u32 | bar_flags))?;
        }
        s = self.control(s, code)?;
        if s.live.hardware_base != to.base || s.live.programmed != code {
            return None;
        }
        if s.live.assigned != to {
            self.change(s, effect::assign(to))?;
        }
        Some(())
    }
}

impl<B: endpoint> device_owner for adapter<B> {
    fn take_approval(&mut self) -> Option<authorization> {
        if self.lease.is_some() || self.retired {
            return None;
        }
        self.lease = self.bus.take();
        self.lease
    }

    fn sample(&mut self, lease: authorization) -> Option<observation> {
        Some(self.capture(lease)?.live)
    }

    fn compare_and_apply(
        &mut self,
        expected: observation,
        operation: action,
        lease: authorization,
    ) -> bool {
        let Some(s) = self.capture(lease) else {
            return false;
        };
        if s.live != expected || self.sealed.is_some() {
            self.retired = true;
            return false;
        }
        let p = lease.request;
        let old = p.original;
        let new = p.target;
        let exact = |region: span| {
            s.live.hardware_base == region.base
                && s.live.assigned == region
                && Some(s.live.programmed) == region.encoding(p.function.sizes)
        };
        let active = s.live.command == memory_enabled;
        match operation {
            action::disable_original if active && exact(old) => {}
            action::disable_target if active && exact(new) => {}
            action::enable_target if !active && exact(new) => {}
            action::enable_original if !active && exact(old) => {}
            action::apply_target if exact(old) => return self.move_disabled(s, new).is_some(),
            action::restore_original
                if [old, new].contains(&s.live.assigned)
                    && [old.base, new.base].contains(&s.live.hardware_base)
                    && [old, new]
                        .iter()
                        .any(|r| r.encoding(p.function.sizes) == Some(s.live.programmed)) =>
            {
                return self.move_disabled(s, old).is_some();
            }
            action::seal_target if active && exact(new) => {
                return self.change(s, effect::seal(new)).is_some();
            }
            action::seal_original if active && exact(old) => {
                return self.change(s, effect::seal(old)).is_some();
            }
            _ => return false,
        }
        self.change(s, effect::command(s.live.command ^ 2))
            .is_some()
    }
}
