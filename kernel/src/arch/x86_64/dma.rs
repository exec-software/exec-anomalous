//! Kernel-private frame ownership for the coherent x86-64 bootstrap path.
//!
//! A window limits allocation. It provides no IOMMU isolation. A device owner
//! must bind the grant before publishing its address and keep it bound until
//! the hardware can no longer fetch from or write to that extent. Losing a
//! handle never returns its frames to the free pool.
#![allow(dead_code)]

#[cfg(test)]
extern crate std;

use crate::memory::address_limit;
use crate::memory::physical::{
    frame_accounting, frame_allocator, frame_error, frame_lease, frame_purpose, frame_size,
    physical_range,
};
use core::sync::atomic::{Ordering, compiler_fence, fence};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct dma_window {
    base: u64,
    length: u64,
}

impl dma_window {
    pub(super) const fn new(base: u64, length: u64) -> Result<Self, dma_error> {
        let Some(end) = base.checked_add(length) else {
            return Err(dma_error::window_overflow);
        };
        if length == 0 || !base.is_multiple_of(frame_size) || !length.is_multiple_of(frame_size) {
            return Err(dma_error::unaligned_window);
        }
        if end > address_limit {
            return Err(dma_error::extent_outside_window);
        }
        Ok(Self { base, length })
    }

    pub(super) const fn base(self) -> u64 {
        self.base
    }

    pub(super) const fn length(self) -> u64 {
        self.length
    }

    pub(super) const fn end(self) -> u64 {
        self.base + self.length
    }

    fn contains(self, range: physical_range) -> bool {
        range.length != 0
            && range.base >= self.base
            && range.end().is_some_and(|end| end <= self.end())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum dma_error {
    unaligned_window,
    window_overflow,
    allocator(frame_error),
    foreign_grant,
    extent_outside_window,
    verification_failed,
}

impl dma_error {
    pub(super) const fn reason(self) -> &'static str {
        match self {
            Self::unaligned_window => "unaligned_window",
            Self::window_overflow => "window_overflow",
            Self::allocator(frame_error::lease_bound) => "lease_bound",
            Self::allocator(frame_error::clearing_failed) => "clearing_failed",
            Self::allocator(frame_error::out_of_memory) => "out_of_memory",
            Self::allocator(_) => "allocator_failed",
            Self::foreign_grant => "foreign_grant",
            Self::extent_outside_window => "extent_outside_window",
            Self::verification_failed => "verification_failed",
        }
    }
}

impl From<frame_error> for dma_error {
    fn from(error: frame_error) -> Self {
        match error {
            frame_error::foreign_lease => Self::foreign_grant,
            other => Self::allocator(other),
        }
    }
}

/// A non-copyable claim. Only the allocator may transition it or touch bytes.
/// The address is a descriptor value, never an independently usable CPU slice.
#[derive(Debug)]
#[must_use = "retain through quiescence and return to the issuing frame allocator"]
pub(super) struct dma_grant {
    lease: frame_lease,
    window: dma_window,
}

impl dma_grant {
    pub(super) fn physical_base(&self) -> u64 {
        self.lease.range().map_or(0, |range| range.base)
    }

    pub(super) fn length(&self) -> usize {
        self.lease.range().map_or(0, |range| range.length as usize)
    }
}

/// The production ledger is the published bootstrap ledger. Host proofs
/// borrow their ledger from the fixture and never dereference guest addresses.
#[cfg(not(test))]
pub(crate) type dma_allocator<'a> = dma_pool<'a, 'static>;
#[cfg(test)]
pub(crate) type dma_allocator<'a> = dma_pool<'a, 'a>;

pub(crate) struct dma_pool<'a, 'ledger> {
    allocator: &'a mut frame_allocator<'ledger>,
    window: dma_window,
    memory: dma_memory,
}

impl<'a, 'ledger> dma_pool<'a, 'ledger> {
    /// # Safety
    /// Throughout this borrow the BSP exclusively controls the ledger and
    /// stable write-back identity mapping of its allocatable RAM in the window.
    /// No caller may publish an address before binding its grant. Hardware must
    /// honor the selected extents and the owner's stop protocol.
    pub(super) unsafe fn new(
        allocator: &'a mut frame_allocator<'ledger>,
        window: dma_window,
    ) -> Self {
        Self {
            allocator,
            window,
            memory: dma_memory::default(),
        }
    }

    pub(super) fn accounting(&self) -> frame_accounting {
        self.allocator.accounting()
    }

    pub(super) fn allocate(
        &mut self,
        frame_count: usize,
        alignment_frames: usize,
    ) -> Result<dma_grant, dma_error> {
        let window = self.window;
        // The null page is never a usable CPU mapping or DMA descriptor.
        let first = window.base().max(frame_size);
        let extent = physical_range::new(first, window.end() - first);
        let memory = &mut self.memory;
        // SAFETY: The bounded search checks the complete extent before this
        // callback. The constructor guarantees its exclusive identity mapping.
        let lease = unsafe {
            self.allocator.allocate_in_with(
                extent,
                frame_count,
                alignment_frames,
                frame_purpose::data,
                |range| window.contains(range) && memory.fill_and_verify(range, 0),
            )
        }?;
        Ok(dma_grant { lease, window })
    }

    pub(super) fn is_bound(&self, grant: &dma_grant) -> Result<bool, dma_error> {
        if grant.window != self.window {
            return Err(dma_error::foreign_grant);
        }
        Ok(self.allocator.is_bound(&grant.lease)?)
    }

    fn cpu_range(&self, grant: &dma_grant) -> Result<physical_range, dma_error> {
        if self.is_bound(grant)? {
            return Err(frame_error::lease_bound.into());
        }
        grant
            .lease
            .range()
            .filter(|range| self.window.contains(*range))
            .ok_or(dma_error::extent_outside_window)
    }

    /// Transfer only an aligned word, never a slice or pointer which could
    /// survive the next bind. Offsets are in bytes, relative to the grant.
    fn word_address(&self, grant: &dma_grant, offset: usize) -> Result<usize, dma_error> {
        let range = self.cpu_range(grant)?;
        if !offset.is_multiple_of(8) || offset > range.length as usize - 8 {
            return Err(dma_error::extent_outside_window);
        }
        Ok(range.base as usize + offset)
    }

    pub(super) fn read_word(&self, grant: &dma_grant, offset: usize) -> Result<u64, dma_error> {
        let address = self.word_address(grant, offset)?;
        #[cfg(test)]
        let word = self.memory.words[address / 8];
        #[cfg(not(test))]
        // SAFETY: The word is aligned and entirely within the CPU-owned,
        // exclusively mapped grant. No hardware binding remains.
        let word = unsafe { core::ptr::without_provenance::<u64>(address).read_volatile() };
        Ok(word)
    }

    pub(super) fn write_word(
        &mut self,
        grant: &mut dma_grant,
        offset: usize,
        value: u64,
    ) -> Result<(), dma_error> {
        let address = self.word_address(grant, offset)?;
        #[cfg(test)]
        {
            self.memory.words[address / 8] = value;
        }
        #[cfg(not(test))]
        // SAFETY: The same checked exclusive extent as read_word.
        unsafe {
            core::ptr::without_provenance_mut::<u64>(address).write_volatile(value)
        };
        Ok(())
    }

    pub(super) fn fill_and_verify(
        &mut self,
        grant: &mut dma_grant,
        byte: u8,
    ) -> Result<(), dma_error> {
        let range = self.cpu_range(grant)?;
        // SAFETY: This ledger still owns the whole range and no binding is active.
        if unsafe { self.memory.fill_and_verify(range, byte) } {
            Ok(())
        } else {
            Err(dma_error::verification_failed)
        }
    }

    pub(super) fn verify(&self, grant: &dma_grant, byte: u8) -> Result<(), dma_error> {
        let range = self.cpu_range(grant)?;
        // SAFETY: Same exclusive CPU ownership check as fill_and_verify.
        if unsafe { self.memory.verify(range, byte) } {
            Ok(())
        } else {
            Err(dma_error::verification_failed)
        }
    }

    pub(super) fn bind(&mut self, grant: &mut dma_grant) -> Result<(), dma_error> {
        self.cpu_range(grant)?;
        self.allocator.bind(&grant.lease)?;
        // Publish CPU initialization before the controller sees its address.
        fence(Ordering::SeqCst);
        Ok(())
    }

    /// # Safety
    /// The owner has proved the controller quiescent and withdrawn every
    /// hardware reference. Neither timeout nor a stop request proves this.
    pub(super) unsafe fn unbind(&mut self, grant: &mut dma_grant) -> Result<(), dma_error> {
        if !self.is_bound(grant)? {
            return Err(frame_error::lease_not_bound.into());
        }
        fence(Ordering::SeqCst);
        Ok(self.allocator.unbind(&grant.lease)?)
    }

    pub(super) fn release(&mut self, grant: &mut dma_grant) -> Result<(), dma_error> {
        self.cpu_range(grant)?;
        let memory = &mut self.memory;
        // SAFETY: The authoritative lease is unbound. Its release callback
        // has exclusive access until all words have been cleared and read back.
        // On failure the same handle still owns the frames for a later retry.
        unsafe {
            self.allocator
                .release_with(&mut grant.lease, |range| memory.fill_and_verify(range, 0))?;
        }
        Ok(())
    }
}

#[derive(Default)]
struct dma_memory {
    #[cfg(test)]
    words: std::vec::Vec<u64>,
    #[cfg(test)]
    corrupt_next_clear: bool,
}

impl dma_memory {
    /// # Safety
    /// Only pass a complete, frame-aligned, CPU-owned extent validated against
    /// the constructor's window by the current allocator borrow.
    unsafe fn fill_and_verify(&mut self, range: physical_range, byte: u8) -> bool {
        let count = range.length as usize / size_of::<u64>();
        let value = u64::from_ne_bytes([byte; 8]);
        #[cfg(not(test))]
        let base = core::ptr::without_provenance_mut::<u64>(range.base as usize);
        #[cfg(test)]
        let base = {
            let start = range.base as usize / size_of::<u64>();
            let Some(words) = self.words.get_mut(start..start + count) else {
                return false;
            };
            words.as_mut_ptr()
        };
        for index in 0..count {
            // SAFETY: Every aligned word lies in the exclusive extent.
            unsafe { base.wrapping_add(index).write_volatile(value) };
        }
        #[cfg(test)]
        if byte == 0 && core::mem::take(&mut self.corrupt_next_clear) {
            // SAFETY: The extent contains at least one whole page.
            unsafe { base.wrapping_add(count - 1).write_volatile(1) };
        }
        compiler_fence(Ordering::SeqCst);
        // SAFETY: The same exclusive mapping remains valid through readback.
        unsafe { self.verify(range, byte) }
    }

    /// # Safety
    /// The range has the same requirements as fill_and_verify.
    unsafe fn verify(&self, range: physical_range, byte: u8) -> bool {
        let count = range.length as usize / size_of::<u64>();
        let value = u64::from_ne_bytes([byte; 8]);
        #[cfg(not(test))]
        let base = core::ptr::without_provenance::<u64>(range.base as usize);
        #[cfg(test)]
        let base = {
            let start = range.base as usize / size_of::<u64>();
            let Some(words) = self.words.get(start..start + count) else {
                return false;
            };
            words.as_ptr()
        };
        (0..count).all(|index| {
            // SAFETY: Whole pages were verified to lie within the mapping.
            unsafe { base.wrapping_add(index).read_volatile() == value }
        })
    }
}

#[cfg(test)]
pub(super) fn with_test_allocator<R>(run: impl FnOnce(&mut dma_allocator<'_>) -> R) -> R {
    use crate::boot_omen::memory_region;
    let mut ledger = [0u8; 4];
    let region = memory_region {
        base: 0,
        length: 16 * frame_size,
        kind: 1,
        attributes: 1,
    };
    let mut frames = frame_allocator::initialize(&mut ledger, &[region], &[]).unwrap();
    let window = dma_window::new(3 * frame_size, 10 * frame_size).unwrap();
    // SAFETY: Test builds exclusively use owned, aligned backing indexed by
    // guest offsets. No identity pointer exists in the test implementation.
    let mut dma = unsafe { dma_allocator::new(&mut frames, window) };
    dma.memory.words = std::vec![u64::MAX; region.length as usize / size_of::<u64>()];
    run(&mut dma)
}

#[cfg(test)]
mod tests {
    use super::*;

    const page: u64 = frame_size;
    const words_per_page: usize = page as usize / size_of::<u64>();

    #[test]
    fn windows_require_whole_identity_mapped_pages_and_checked_arithmetic() {
        assert_eq!(dma_window::new(0, 0), Err(dma_error::unaligned_window));
        assert_eq!(dma_window::new(1, page), Err(dma_error::unaligned_window));
        assert_eq!(
            dma_window::new(page, page + 1),
            Err(dma_error::unaligned_window)
        );
        assert_eq!(
            dma_window::new(u64::MAX - page + 1, page),
            Err(dma_error::window_overflow)
        );
        assert_eq!(
            dma_window::new(address_limit, page),
            Err(dma_error::extent_outside_window)
        );
        let window = dma_window::new(address_limit - page, page).unwrap();
        assert_eq!(window.end(), address_limit);
        assert!(window.contains(physical_range::new(address_limit - page, page)));
        assert!(!window.contains(physical_range::new(address_limit - page, page + 1)));
        assert!(!window.contains(physical_range::new(address_limit - page, 0)));
        assert!(!window.contains(physical_range::new(u64::MAX - 1, page)));
    }

    #[test]
    fn search_skips_lower_free_ram_and_preserves_adjacent_sentinels() {
        with_test_allocator(|dma| {
            let initial = dma.accounting();
            let mut grant = dma.allocate(2, 4).unwrap();
            assert_eq!(grant.physical_base(), 4 * page);
            assert_eq!(grant.length(), 2 * page as usize);
            assert_eq!(dma.accounting().free, initial.free - 2);
            dma.verify(&grant, 0).unwrap();
            dma.fill_and_verify(&mut grant, 0x5a).unwrap();
            assert_eq!(dma.verify(&grant, 0), Err(dma_error::verification_failed));
            dma.release(&mut grant).unwrap();
            assert_eq!(dma.accounting(), initial);
            for (index, &word) in dma.memory.words.iter().enumerate() {
                let wiped = (4..6).contains(&(index / words_per_page));
                assert_eq!(word, if wiped { 0 } else { u64::MAX });
            }
        });
    }

    #[test]
    fn allocation_misses_do_not_touch_bytes_or_consume_records() {
        with_test_allocator(|dma| {
            let initial = dma.accounting();
            for (count, alignment) in [(0, 1), (1, 0), (1, 3), (11, 1), (6, 8), (usize::MAX, 1)] {
                assert!(dma.allocate(count, alignment).is_err());
            }
            assert_eq!(dma.accounting(), initial);
            assert!(dma.memory.words.iter().all(|word| *word == u64::MAX));
            let mut full = dma.allocate(10, 1).unwrap();
            assert_eq!(full.physical_base(), 3 * page);
            assert_eq!(
                dma.allocate(1, 1).unwrap_err(),
                dma_error::allocator(frame_error::out_of_memory)
            );
            dma.release(&mut full).unwrap();
            assert_eq!(dma.accounting(), initial);
        });
    }

    #[test]
    fn null_descriptor_page_is_never_allocated() {
        with_test_allocator(|dma| {
            dma.window = dma_window::new(0, page).unwrap();
            assert!(dma.allocate(1, 1).is_err());
            dma.window = dma_window::new(0, 2 * page).unwrap();
            let mut grant = dma.allocate(1, 1).unwrap();
            assert_eq!(grant.physical_base(), page);
            dma.release(&mut grant).unwrap();
            assert!(
                dma.memory.words[..words_per_page]
                    .iter()
                    .all(|word| *word == u64::MAX)
            );
        });
    }

    #[test]
    fn words_cannot_cross_the_checked_extent_or_a_handoff() {
        with_test_allocator(|dma| {
            let mut grant = dma.allocate(1, 1).unwrap();
            for offset in [1, 4092, 4096, usize::MAX - 7, usize::MAX] {
                assert_eq!(
                    dma.write_word(&mut grant, offset, 1),
                    Err(dma_error::extent_outside_window)
                );
                assert_eq!(
                    dma.read_word(&grant, offset),
                    Err(dma_error::extent_outside_window)
                );
            }
            dma.write_word(&mut grant, 4088, 987).unwrap();
            assert_eq!(dma.read_word(&grant, 4088), Ok(987));
            dma.bind(&mut grant).unwrap();
            assert!(dma.write_word(&mut grant, 0, 0).is_err());
            assert!(dma.read_word(&grant, 4088).is_err());
            // SAFETY: No device exists in this model and no address escaped.
            unsafe { dma.unbind(&mut grant) }.unwrap();
            dma.release(&mut grant).unwrap();
            assert!(dma.read_word(&grant, 0).is_err());
        });
    }

    #[test]
    fn binding_withholds_cpu_access_and_release_until_fenced() {
        with_test_allocator(|dma| {
            let initial = dma.accounting();
            let mut grant = dma.allocate(1, 1).unwrap();
            dma.fill_and_verify(&mut grant, 0xa5).unwrap();
            dma.bind(&mut grant).unwrap();
            assert_eq!(dma.accounting().bound_leases, initial.bound_leases + 1);
            let bound = Err(dma_error::allocator(frame_error::lease_bound));
            assert_eq!(dma.bind(&mut grant), bound);
            assert_eq!(dma.fill_and_verify(&mut grant, 0), bound);
            assert_eq!(dma.verify(&grant, 0xa5), bound);
            assert_eq!(dma.release(&mut grant), bound);
            assert!(dma.is_bound(&grant).unwrap());
            let mut other = dma.allocate(1, 1).unwrap();
            assert_ne!(other.physical_base(), grant.physical_base());
            dma.release(&mut other).unwrap();
            // SAFETY: No DMA engine exists in this isolated ledger fixture.
            unsafe { dma.unbind(&mut grant) }.unwrap();
            dma.verify(&grant, 0xa5).unwrap();
            dma.release(&mut grant).unwrap();
            assert_eq!(dma.accounting(), initial);
        });
    }

    #[test]
    fn foreign_and_retired_grants_cannot_clear_or_bind_new_owners() {
        with_test_allocator(|dma| {
            let mut grant = dma.allocate(1, 1).unwrap();
            let address = grant.physical_base();
            with_test_allocator(|other| {
                let mut owned = other.allocate(1, 1).unwrap();
                assert_eq!(owned.physical_base(), address);
                other.fill_and_verify(&mut owned, 0x44).unwrap();
                assert_eq!(other.bind(&mut grant), Err(dma_error::foreign_grant));
                assert_eq!(other.release(&mut grant), Err(dma_error::foreign_grant));
                other.verify(&owned, 0x44).unwrap();
                other.release(&mut owned).unwrap();
            });
            dma.release(&mut grant).unwrap();
            assert_eq!((grant.physical_base(), grant.length()), (0, 0));
            let mut next = dma.allocate(1, 1).unwrap();
            assert_eq!(next.physical_base(), address);
            dma.fill_and_verify(&mut next, 0x33).unwrap();
            let retired = Err(dma_error::allocator(frame_error::lease_inactive));
            assert_eq!(dma.bind(&mut grant), retired);
            assert_eq!(dma.release(&mut grant), retired);
            dma.verify(&next, 0x33).unwrap();
            dma.release(&mut next).unwrap();
        });
    }

    #[test]
    fn clear_failure_before_issue_is_atomic_and_retirement_is_retryable() {
        with_test_allocator(|dma| {
            let baseline = dma.accounting();
            let failed = dma_error::allocator(frame_error::clearing_failed);
            dma.memory.corrupt_next_clear = true;
            assert_eq!(dma.allocate(2, 1).unwrap_err(), failed);
            assert_eq!(dma.accounting(), baseline);
            let mut grant = dma.allocate(2, 1).unwrap();
            dma.verify(&grant, 0).unwrap();
            let allocated = dma.accounting();
            dma.memory.corrupt_next_clear = true;
            assert_eq!(dma.release(&mut grant), Err(failed));
            assert_eq!(dma.accounting(), allocated);
            assert_eq!(dma.verify(&grant, 0), Err(dma_error::verification_failed));
            dma.release(&mut grant).unwrap();
            assert_eq!(dma.accounting(), baseline);
        });
    }
}
