//! Prepublication DATA storage for zero backing and an exact retained snapshot.
//!
//! The borrowed mapping keeps its actual allocation identity alive, including
//! across failed operations. Region/offset/count select storage only: they do
//! not authenticate prior writable admission, sealed source bytes, Linux history
//! or a scheduler invocation. A future adapter must join those separate proofs.
//! Nothing here attaches a leaf, admits a copy or resumes a caller. Do not use
//! this owner's prepublication cleanup after exposing either allocation to any
//! hardware/software consumer; publication requires a separate ownership API.

use super::*;
use crate::arch::x86_64::owned_source::source_memory;

pub(in crate::arch::x86_64) const zero_backing_page_limit: usize = 512;
const chunk_bytes: usize = page_size as usize;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::arch::x86_64) enum zero_backing_phase {
    empty,
    preparing,
    ready,
    failed,
    cleaning,
    released,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::arch::x86_64) enum zero_backing_error {
    invalid_request,
    invalid_phase,
    source_owner(mapping_error),
    frame(frame_error),
    source_extent,
    backing_extent,
    binding,
    overlap,
    source_read,
    snapshot_write,
    snapshot_read,
    snapshot_mismatch,
    source_changed,
    fresh_read,
    fresh_nonzero,
}

/// No automatic Drop cleanup, Clone or publication capability exists. Every
/// acquired lease stays owned until verified clearing/release succeeds. The
/// immutable source borrow prevents release/reallocation ABA without retaining
/// a borrow of the allocator; cleanup can therefore still mutate its ledger.
#[must_use = "retain both DATA leases until explicit verified cleanup succeeds"]
pub(in crate::arch::x86_64) struct zero_backing<'a> {
    source: &'a staged_mapping,
    source_region: usize,
    source_offset: u64,
    fresh_pages: usize,
    snapshot_pages: usize,
    fresh: Option<retained_lease>,
    snapshot: Option<retained_lease>,
    copied_bytes: u64,
    phase: zero_backing_phase,
}

impl<'a> zero_backing<'a> {
    /// Inert checked shape. Actual allocator lineage is checked before the
    /// first allocation and again before every subsequent content inspection.
    pub(in crate::arch::x86_64) fn new(
        source: &'a staged_mapping,
        fresh_pages: usize,
        snapshot_region: usize,
        snapshot_offset: u64,
        snapshot_pages: usize,
    ) -> Result<Self, zero_backing_error> {
        if !(1..=zero_backing_page_limit).contains(&fresh_pages)
            || !(1..=zero_backing_page_limit).contains(&snapshot_pages)
            || !snapshot_offset.is_multiple_of(page_size)
        {
            return Err(zero_backing_error::invalid_request);
        }
        let owner = Self {
            source,
            source_region: snapshot_region,
            source_offset: snapshot_offset,
            fresh_pages,
            snapshot_pages,
            fresh: None,
            snapshot: None,
            copied_bytes: 0,
            phase: zero_backing_phase::empty,
        };
        owner.source_range()?;
        Ok(owner)
    }

    pub(in crate::arch::x86_64) const fn phase(&self) -> zero_backing_phase {
        self.phase
    }

    pub(in crate::arch::x86_64) fn is_ready(&self) -> bool {
        self.phase == zero_backing_phase::ready
    }

    pub(in crate::arch::x86_64) fn retained_pages(&self) -> usize {
        self.fresh
            .iter()
            .chain(self.snapshot.iter())
            .map(|owner| owner.lease.frame_count())
            .sum()
    }

    pub(in crate::arch::x86_64) fn retained_leases(&self) -> usize {
        usize::from(self.fresh.is_some()) + usize::from(self.snapshot.is_some())
    }

    pub(in crate::arch::x86_64) const fn copied_bytes(&self) -> u64 {
        self.copied_bytes
    }

    /// Diagnostic geometry only, not permission to publish, copy or release.
    pub(in crate::arch::x86_64) fn fresh_range(&self) -> Option<physical_range> {
        self.fresh.as_ref()?.lease.range()
    }

    /// Diagnostic geometry only. No API exposes mutable access to the snapshot.
    pub(in crate::arch::x86_64) fn snapshot_range(&self) -> Option<physical_range> {
        self.snapshot.as_ref()?.lease.range()
    }

    /// Allocate two DATA-only leases, capture/read back the complete selected
    /// interval and independently inspect every fresh byte as zero. No page
    /// table is allocated or changed. Failure after preparation starts makes
    /// this owner cleanup-only; effect-free duplicate/phase rejection preserves
    /// the existing phase and never reopens a failed or released owner.
    /// All scratch is erased even on metadata rejection or partial I/O failure.
    ///
    /// # Safety
    /// The embedding owns an independently live physical-access backend and
    /// authentic allocator, excludes every writer/consumer of source storage,
    /// and keeps the source mapping alive. Scratch is exclusive initialized
    /// kernel memory, disjoint from source, allocations and privileged aliases.
    /// Neither new allocation may have been exposed or published. Preserve
    /// sole-BSP IF-clear/NMI-masked exclusion through this complete operation.
    pub(in crate::arch::x86_64) unsafe fn prepare(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        memory: &mut impl source_memory,
        scratch: (&mut [u8; chunk_bytes], &mut [u8; chunk_bytes]),
    ) -> Result<(), zero_backing_error> {
        let result = if self.phase != zero_backing_phase::empty {
            Err(zero_backing_error::invalid_phase)
        } else {
            self.phase = zero_backing_phase::preparing;
            // SAFETY: The caller retains the complete excluded ownership and
            // scratch contract through every synchronous operation below.
            let result = unsafe {
                self.prepare_inner(allocator, memory, (&mut *scratch.0, &mut *scratch.1))
            };
            self.phase = if result.is_ok() {
                zero_backing_phase::ready
            } else {
                zero_backing_phase::failed
            };
            result
        };
        wipe(scratch);
        result
    }

    unsafe fn prepare_inner(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        memory: &mut impl source_memory,
        scratch: (&mut [u8; chunk_bytes], &mut [u8; chunk_bytes]),
    ) -> Result<(), zero_backing_error> {
        self.verify_source(allocator)?;
        // SAFETY: Each callback exclusively initializes allocator-selected RAM.
        // Each returned lease is retained before its separate fallible bind.
        unsafe {
            allocate_slot(&mut self.fresh, self.fresh_pages, allocator, memory)?;
            allocate_slot(&mut self.snapshot, self.snapshot_pages, allocator, memory)?;
        }
        let (source, fresh, snapshot) = self.verified_ranges(allocator)?;
        let mut offset = 0;
        while offset < source.length {
            let count = (source.length - offset).min(chunk_bytes as u64) as usize;
            let original = physical_range::new(source.base + offset, count as u64);
            let captured = physical_range::new(snapshot.base + offset, count as u64);
            // SAFETY: Complete source/snapshot ranges were authenticated and
            // proven disjoint. Bounded scratch never aliases either owner.
            unsafe {
                if !memory.read(original, &mut scratch.0[..count]) {
                    return Err(zero_backing_error::source_read);
                }
                if !memory.write(captured, &scratch.0[..count]) {
                    return Err(zero_backing_error::snapshot_write);
                }
                if !memory.read(captured, &mut scratch.1[..count]) {
                    return Err(zero_backing_error::snapshot_read);
                }
            }
            if scratch.0[..count] != scratch.1[..count] {
                return Err(zero_backing_error::snapshot_mismatch);
            }
            offset += count as u64;
            self.copied_bytes = offset;
        }
        // Recompare the complete source interval after capture, not merely its
        // latest chunk. The fresh zero check includes every rounded byte.
        // SAFETY: The same excluded owners and scratch remain live.
        unsafe { inspect(memory, source, fresh, snapshot, scratch) }
    }

    /// Compare exact bytes, never a hash: current original interval against its
    /// immutable capture, plus complete fresh zeroing. This covers previously
    /// mutable bytes only; a future adapter must separately recheck the sealed
    /// source and every original immutable destination byte and old slack.
    ///
    /// # Safety
    /// Same retained, excluded, nonaliasing prepublication contract as prepare.
    pub(in crate::arch::x86_64) unsafe fn verify_initial(
        &mut self,
        allocator: &frame_allocator<'_>,
        memory: &mut impl source_memory,
        scratch: (&mut [u8; chunk_bytes], &mut [u8; chunk_bytes]),
    ) -> Result<(), zero_backing_error> {
        let result = if self.phase != zero_backing_phase::ready {
            Err(zero_backing_error::invalid_phase)
        } else {
            let result = (|| {
                let (source, fresh, snapshot) = self.verified_ranges(allocator)?;
                if self.copied_bytes != source.length {
                    return Err(zero_backing_error::invalid_phase);
                }
                // SAFETY: Same complete owner/exclusion/scratch contract.
                unsafe {
                    inspect(
                        memory,
                        source,
                        fresh,
                        snapshot,
                        (&mut *scratch.0, &mut *scratch.1),
                    )
                }
            })();
            if result.is_err() {
                self.phase = zero_backing_phase::failed;
            }
            result
        };
        wipe(scratch);
        result
    }

    /// Retryable cleanup of storage that has never been published. It does not
    /// release or modify the borrowed source mapping. Successful cleanup cannot
    /// reopen this owner; drop its immutable borrow before cleaning the source.
    ///
    /// # Safety
    /// No hardware, PTE, saved continuation or other software consumer can name
    /// either new allocation. The independent backend remains valid through
    /// all clear/readback operations. Retain this owner after every failure.
    pub(in crate::arch::x86_64) unsafe fn cleanup(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        memory: &mut impl source_memory,
    ) -> Result<(), zero_backing_error> {
        if self.phase == zero_backing_phase::released {
            return Ok(());
        }
        self.phase = zero_backing_phase::cleaning;
        // Validate every remaining handle before unbinding either one. A failed
        // clear leaves its live unbound lease stored for a later explicit retry.
        for retained in self.fresh.iter().chain(self.snapshot.iter()) {
            if allocator
                .is_bound(&retained.lease)
                .map_err(zero_backing_error::frame)?
                != retained.bound
            {
                return Err(zero_backing_error::binding);
            }
        }
        // SAFETY: Neither allocation has ever been published and all consumers
        // remain absent. Snapshot retirement precedes fresh storage retirement.
        unsafe {
            release_slot(&mut self.snapshot, allocator, memory)?;
            release_slot(&mut self.fresh, allocator, memory)?;
        }
        self.copied_bytes = 0;
        self.phase = zero_backing_phase::released;
        Ok(())
    }

    fn source_range(&self) -> Result<physical_range, zero_backing_error> {
        if !self.source.is_ready() {
            return Err(zero_backing_error::source_extent);
        }
        let original = self
            .source
            .data_range(self.source_region)
            .ok_or(zero_backing_error::source_extent)?;
        let length = self.snapshot_pages as u64 * page_size;
        let end = self
            .source_offset
            .checked_add(length)
            .ok_or(zero_backing_error::source_extent)?;
        let base = original
            .base
            .checked_add(self.source_offset)
            .ok_or(zero_backing_error::source_extent)?;
        if end > original.length || base.checked_add(length).is_none() {
            return Err(zero_backing_error::source_extent);
        }
        Ok(physical_range::new(base, length))
    }

    fn verify_source(
        &self,
        allocator: &frame_allocator<'_>,
    ) -> Result<physical_range, zero_backing_error> {
        self.source
            .verify_ownership(allocator)
            .map_err(zero_backing_error::source_owner)?;
        self.source_range()
    }

    fn verified_ranges(
        &self,
        allocator: &frame_allocator<'_>,
    ) -> Result<(physical_range, physical_range, physical_range), zero_backing_error> {
        let source = self.verify_source(allocator)?;
        let fresh = bound_range(self.fresh.as_ref(), self.fresh_pages, allocator)?;
        let snapshot = bound_range(self.snapshot.as_ref(), self.snapshot_pages, allocator)?;
        disjoint(fresh, snapshot)?;
        // Include the complete original allocation, untouched regions and all
        // source tables, not only the selected snapshot interval.
        for retained in self
            .source
            .tables
            .iter()
            .chain(self.source.data.iter().flatten())
        {
            let range = retained
                .lease
                .range()
                .ok_or(zero_backing_error::source_extent)?;
            disjoint(fresh, range)?;
            disjoint(snapshot, range)?;
        }
        Ok((source, fresh, snapshot))
    }
}

unsafe fn allocate_slot(
    slot: &mut Option<retained_lease>,
    pages: usize,
    allocator: &mut frame_allocator<'_>,
    memory: &mut impl source_memory,
) -> Result<(), zero_backing_error> {
    if slot.is_some() {
        return Err(zero_backing_error::invalid_phase);
    }
    // SAFETY: Caller grants exclusive allocator-selected RAM initialization.
    let lease = unsafe {
        allocator.allocate_with(pages, 1, frame_purpose::data, |range| {
            memory.clear_and_verify(range)
        })
    }
    .map_err(zero_backing_error::frame)?;
    *slot = Some(retained_lease {
        lease,
        bound: false,
    });
    let retained = slot.as_mut().ok_or(zero_backing_error::invalid_phase)?;
    allocator
        .bind(&retained.lease)
        .map_err(zero_backing_error::frame)?;
    retained.bound = true;
    Ok(())
}

fn bound_range(
    slot: Option<&retained_lease>,
    pages: usize,
    allocator: &frame_allocator<'_>,
) -> Result<physical_range, zero_backing_error> {
    let retained = slot.ok_or(zero_backing_error::backing_extent)?;
    let range = checked_range(&retained.lease, frame_purpose::data, pages)
        .map_err(|_| zero_backing_error::backing_extent)?;
    if !retained.bound || allocator.is_bound(&retained.lease) != Ok(true) {
        return Err(zero_backing_error::binding);
    }
    Ok(range)
}

unsafe fn release_slot(
    slot: &mut Option<retained_lease>,
    allocator: &mut frame_allocator<'_>,
    memory: &mut impl source_memory,
) -> Result<(), zero_backing_error> {
    let Some(retained) = slot.as_mut() else {
        return Ok(());
    };
    if retained.bound {
        allocator
            .unbind(&retained.lease)
            .map_err(zero_backing_error::frame)?;
        retained.bound = false;
    }
    // SAFETY: Caller proved no consumer; false clearing retains the live lease.
    unsafe { allocator.release_with(&mut retained.lease, |range| memory.clear_and_verify(range)) }
        .map_err(zero_backing_error::frame)?;
    *slot = None;
    Ok(())
}

fn disjoint(left: physical_range, right: physical_range) -> Result<(), zero_backing_error> {
    let left_end = left.end().ok_or(zero_backing_error::backing_extent)?;
    let right_end = right.end().ok_or(zero_backing_error::backing_extent)?;
    if left.length == 0 || right.length == 0 || (left.base < right_end && right.base < left_end) {
        Err(zero_backing_error::overlap)
    } else {
        Ok(())
    }
}

unsafe fn inspect(
    memory: &mut impl source_memory,
    source: physical_range,
    fresh: physical_range,
    snapshot: physical_range,
    scratch: (&mut [u8; chunk_bytes], &mut [u8; chunk_bytes]),
) -> Result<(), zero_backing_error> {
    let mut offset = 0;
    while offset < source.length {
        let count = (source.length - offset).min(chunk_bytes as u64) as usize;
        // SAFETY: Authenticated whole extents, excluded writers and bounded
        // nonaliasing scratch remain retained by the calling owner.
        unsafe {
            if !memory.read(
                physical_range::new(source.base + offset, count as u64),
                &mut scratch.0[..count],
            ) {
                return Err(zero_backing_error::source_read);
            }
            if !memory.read(
                physical_range::new(snapshot.base + offset, count as u64),
                &mut scratch.1[..count],
            ) {
                return Err(zero_backing_error::snapshot_read);
            }
        }
        if scratch.0[..count] != scratch.1[..count] {
            return Err(zero_backing_error::source_changed);
        }
        offset += count as u64;
    }
    offset = 0;
    while offset < fresh.length {
        let count = (fresh.length - offset).min(chunk_bytes as u64) as usize;
        // SAFETY: Every fresh rounded byte belongs to the retained DATA lease.
        if !unsafe {
            memory.read(
                physical_range::new(fresh.base + offset, count as u64),
                &mut scratch.0[..count],
            )
        } {
            return Err(zero_backing_error::fresh_read);
        }
        if scratch.0[..count].iter().any(|byte| *byte != 0) {
            return Err(zero_backing_error::fresh_nonzero);
        }
        offset += count as u64;
    }
    Ok(())
}

fn wipe(scratch: (&mut [u8; chunk_bytes], &mut [u8; chunk_bytes])) {
    for byte in scratch.0.iter_mut().chain(scratch.1.iter_mut()) {
        // SAFETY: Exclusive initialized scratch; no backend retains its alias.
        unsafe { core::ptr::write_volatile(byte, 0) };
    }
}

#[cfg(test)]
mod tests;
