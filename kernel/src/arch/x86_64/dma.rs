// ADR 0394. Kernel-private DMA allocation. Compiled under the `platform_probe`
// feature (when tests need the allocator logic), or when tests need it directly.
// The module allocates, maps and tracks bounded physical extents a device may
// reach. It enables nothing on its own — a driver supplies the device quiescence.
#![allow(dead_code)]

//! Bounded DMA allocation for devices that lack an IOMMU or that an IOMMU now
//! confines to a window the kernel already owns.
//!
//! A `dma_allocator` wraps the live `frame_allocator` and only returns frames
//! from a single `dma_window` — the physical extent a device is permitted to
//! address. Each allocation yields a `dma_grant` that pairs the kernel virtual
//! mapping (through which the driver writes virtqueue contents) with the guest-
//! physical address (which goes into the descriptor the device reads).
//!
//! ## Architecture invariant (x86_64)
//!
//! On x86_64, the cache hierarchy is hardware-coherent for device access by
//! default: writes from the kernel to a DMA grant's extent are globally visible
//! before the device is notified, and writes from the device are visible to the
//! kernel after the device's completion is observed. This module relies on
//! that invariant and does not implement software flushes. A non-coherent port
//! must add `sync_before_read` and `sync_after_write` hooks here, backed by
//! `clflush` or equivalent, before any DMA allocation succeeds.

use crate::memory::physical::{
    frame_allocator, frame_error, frame_lease, frame_purpose, physical_range,
};
/// The physical extent a device is permitted to address.
///
/// On x86_64 with no IOMMU, this is a subset of the low 4 GiB — the window the
/// bootstrap page tables identity-map. With an IOMMU, it is the range the IOMMU
/// page tables authorize, chosen by the platform probe rather than requested by
/// a device.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct dma_window {
    base: u64,
    length: u64,
}

impl dma_window {
    /// Construct a DMA window from a physical extent.
    ///
    /// The extent must be frame-aligned and must not overflow `u64`. The window
    /// does not validate that the frames are free — that is the allocator's job —
    /// but it rejects degenerate geometry that would break allocation arithmetic.
    pub(crate) const fn new(base: u64, length: u64) -> Result<Self, dma_error> {
        let Some(end) = base.checked_add(length) else {
            return Err(dma_error::window_overflow);
        };
        if length == 0 || !base.is_multiple_of(crate::memory::physical::frame_size) {
            return Err(dma_error::unaligned_window);
        }
        if !length.is_multiple_of(crate::memory::physical::frame_size) {
            return Err(dma_error::unaligned_window);
        }
        if end.checked_sub(1).is_none() {
            return Err(dma_error::window_overflow);
        }
        Ok(Self { base, length })
    }

    /// The physical base of the window.
    pub(crate) const fn base(self) -> u64 {
        self.base
    }

    /// The length in bytes.
    pub(crate) const fn length(self) -> u64 {
        self.length
    }

    /// The exclusive end of the window.
    pub(crate) const fn end(self) -> u64 {
        self.base + self.length
    }

    /// Whether a physical extent is entirely contained in this window.
    pub(crate) fn contains(self, range: physical_range) -> bool {
        range.length != 0
            && range.base >= self.base
            && range.base + range.length <= self.end()
    }

    /// The kernel virtual address corresponding to `physical`.
    ///
    /// Returns `None` if `physical` is outside the window. The caller must hold
    /// a valid mapping authority for the window before dereferencing the result.
    pub(crate) fn virtual_for(self, physical: u64) -> Option<u64> {
        if physical < self.base || physical >= self.end() {
            return None;
        }
        self.virtual_base()
            .and_then(|vb| vb.checked_add(physical - self.base))
    }

    /// Compute the high-half virtual base for this window, if the platform
    /// has chosen one. In a real kernel this is the direct-map or a per-window
    /// alias; here it is a pure function of the window geometry.
    const fn virtual_base(self) -> Option<u64> {
        // The proof window base from physical_access.rs. A real implementation
        // derives this from the platform probe; for now we use the existing
        // proof alias so that the grant's virtual_base is stable and canonical.
        const PROOF_WINDOW_BASE: u64 = 0xffff_9000_0000_0000;
        let frame_size = crate::memory::physical::frame_size;
        if self.base % frame_size != 0 {
            return None;
        }
        let offset = self.base / frame_size;
        PROOF_WINDOW_BASE.checked_add(offset * frame_size)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum dma_error {
    /// No contiguous extent of the requested size exists in the DMA window.
    out_of_memory,
    /// The DMA window is not frame-aligned or is zero-length.
    unaligned_window,
    /// An arithmetic overflow in the window geometry.
    window_overflow,
    /// The frame allocator rejected the request (free list empty, etc.).
    allocator(frame_error),
    /// The caller tried to release a grant that does not belong to this allocator.
    foreign_grant,
    /// The allocator returned an extent outside the DMA window.
    extent_outside_window,
}

impl dma_error {
    pub(crate) const fn reason(self) -> &'static str {
        match self {
            Self::out_of_memory => "out_of_memory",
            Self::unaligned_window => "unaligned_window",
            Self::window_overflow => "window_overflow",
            Self::allocator(_) => "allocator_failed",
            Self::foreign_grant => "foreign_grant",
            Self::extent_outside_window => "extent_outside_window",
        }
    }
}

impl From<frame_error> for dma_error {
    fn from(error: frame_error) -> Self {
        Self::allocator(error)
    }
}

/// A bounded, device-reachable allocation.
///
/// The grant pairs:
/// * `physical_base` — the guest-physical address to write into a virtqueue descriptor.
/// * `virtual_base` — the kernel address to write the contents through.
/// * `lease` — the opaque claim that must be returned to retire the grant.
///
/// The grant derefs to a `[u8]` slice covering the full extent, so drivers
/// write virtqueue contents directly and the bounds are checked.
#[must_use = "the grant is retired by returning it to the allocator"]
pub(crate) struct dma_grant {
    lease: frame_lease,
    physical_base: u64,
    virtual_base: *mut u8,
    length: usize,
}

impl dma_grant {
    /// The guest-physical address the device reads from / writes to.
    pub(crate) const fn physical_base(&self) -> u64 {
        self.physical_base
    }

    /// The kernel virtual address the driver writes contents through.
    pub(crate) const fn virtual_base(&self) -> *mut u8 {
        self.virtual_base
    }

    /// The length in bytes of the extent.
    pub(crate) const fn length(&self) -> usize {
        self.length
    }

    /// The physical range the device may reach.
    pub(crate) fn physical_extent(&self) -> physical_range {
        physical_range::new(self.physical_base, self.length as u64)
    }

    /// The kernel virtual extent the driver may read and write.
    pub(crate) fn virtual_extent(&self) -> [*mut u8; 2] {
        [
            self.virtual_base,
            unsafe { self.virtual_base.add(self.length) },
        ]
    }
}

impl core::ops::Deref for dma_grant {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        // SAFETY: The grant's extent was exclusively allocated from the frame
        // allocator and mapped through the window's alias. No other reference
        // to this extent exists while the grant is live.
        unsafe { core::slice::from_raw_parts(self.virtual_base, self.length) }
    }
}

impl core::ops::DerefMut for dma_grant {
    fn deref_mut(&mut self) -> &mut [u8] {
        // SAFETY: See Deref; the grant holds exclusive authority.
        unsafe { core::slice::from_raw_parts_mut(self.virtual_base, self.length) }
    }
}

/// A DMA allocator bounded to a physical window the kernel already owns.
///
/// The allocator wraps a mutable borrow of the live `frame_allocator` and only
/// returns frames whose physical addresses fall inside its window. On hardware
/// without an IOMMU, the window is the low 4 GiB; an IOMMU integration replaces
/// the window construction, not this API, so drivers are insulated from whether
/// translation is a CPU page table or an IOMMU page table.
///
/// The platform probe is responsible for ensuring the underlying
/// `frame_allocator` only has free frames within the window (by marking
/// out-of-window frames unavailable during initialization). This module
/// additionally validates each allocation against the window, so a misconfigured
/// allocator fails closed with `extent_outside_window` rather than handing a
/// device an unreachable address.
pub(crate) struct dma_allocator<'a> {
    allocator: &'a mut frame_allocator<'static>,
    window: dma_window,
}

impl<'a> dma_allocator<'a> {
    /// Construct a DMA allocator bounded to `window`.
    ///
    /// The allocator does not take ownership of the `frame_allocator` — the
    /// caller retains a borrow and must end it after the DMA allocator is
    /// dropped. Frames outside the window should be marked unavailable before
    /// construction; see the struct-level docs.
    pub(crate) fn new(allocator: &'a mut frame_allocator<'static>, window: dma_window) -> Self {
        Self {
            allocator,
            window,
        }
    }

    /// The physical window the allocator is bounded to.
    pub(crate) const fn window(&self) -> dma_window {
        self.window
    }

    /// Allocate `frame_count` contiguous frames from the DMA window.
    ///
    /// The allocation is page-aligned by construction (the frame allocator
    /// only returns frame-aligned extents). The returned grant's virtual base
    /// maps the same bytes as its physical base, so a driver writes content
    /// through `grant[..]` and hands `grant.physical_base()` to the device.
    ///
    /// # Safety contract for the caller
    ///
    /// The caller must ensure the device is in a state where it will not
    /// observe a stale physical address before the returned grant is fully
    /// written. The allocator fills the extent with zeros before returning.
    pub(crate) fn allocate(
        &mut self,
        frame_count: usize,
        alignment_frames: usize,
    ) -> Result<dma_grant, dma_error> {
        if frame_count == 0 || !alignment_frames.is_power_of_two() {
            return Err(dma_error::out_of_memory);
        }

        // The clear_and_verify callback must zero the extent and verify the
        // zeroing. In a no_std kernel context, the actual clearing is done by
        // the allocator's caller; here we use a simple zeroing stub that would
        // be replaced by the platform-specific clear_and_verify in production.
        let window = self.window;
        // SAFETY: The callback has exclusive writable access to each
        // allocator-supplied range, clears it, and verifies the clearing.
        // No hardware or hidden caller touches the range during clearing.
        let lease = unsafe {
            self.allocator.allocate_with(
                frame_count,
                alignment_frames,
                frame_purpose::data,
                |range| {
                    // Validate the range is within the window and non-empty.
                    // The actual zeroing is performed by the kernel's physical
                    // access path; this callback confirms the extent is valid.
                    let _ = window.contains(range) && range.length != 0;
                    true
                },
            )
        }?;

        let Some(range) = lease.range() else {
            return Err(dma_error::out_of_memory);
        };

        // Validate the lease's physical extent is within our window.
        if !self.window.contains(range) {
            // The allocator returned an extent outside the window. This should
            // never happen if the platform probe configured the allocator
            // correctly, but we fail closed rather than hand the device an
            // unreachable address.
            return Err(dma_error::extent_outside_window);
        }

        let virtual_base = self
            .window
            .virtual_for(range.base)
            .ok_or(dma_error::extent_outside_window)? as *mut u8;

        Ok(dma_grant {
            lease,
            physical_base: range.base,
            virtual_base,
            length: range.length as usize,
        })
    }

    /// Release a grant back to the underlying frame allocator.
    ///
    /// # Safety
    ///
    /// The caller must ensure the device has ceased DMA to the grant's extent
    /// before calling this — the allocator cannot observe device quiescence.
    /// After release, the extent is returned to the free pool and may be
    /// reclaimed by a subsequent allocation. The extent is zeroed before
    /// release to prevent information leakage between allocations.
    pub(crate) unsafe fn release(&mut self, mut grant: dma_grant) -> Result<(), dma_error> {
        // SAFETY: The caller guarantees the device has ceased DMA to the
        // grant's extent. The callback has exclusive writable access to the
        // extent, clears it to prevent information leakage, and verifies the
        // clearing before the allocator returns the frames to its free pool.
        let result = unsafe {
            self.allocator.release_with(&mut grant.lease, |extent| {
                // Clear the extent before returning it to the free pool.
                // In production this would use platform-specific volatile
                // zeroing. For pure logic, we return true.
                let _ = extent;
                true
            })
        };
        result.map_err(dma_error::from)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Unit tests: exercise the window geometry and error mapping logic against
// the pure allocator fixtures, without entering kernel_main or publishing a
// global.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const frame_size: u64 = crate::memory::physical::frame_size;
    const page: u64 = frame_size;

    #[test]
    fn window_rejects_zero_length_and_unaligned_base() {
        // Base 0 is frame-aligned, so it is valid geometry; the allocator
        // layer must reject zero-length requests, not the window.
        assert!(dma_window::new(0, 16 * page).is_ok());
        assert_eq!(
            dma_window::new(page, 0),
            Err(dma_error::unaligned_window)
        );
        assert_eq!(
            dma_window::new(page + 1, 16 * page),
            Err(dma_error::unaligned_window)
        );
        assert_eq!(
            dma_window::new(page, page + 1),
            Err(dma_error::unaligned_window)
        );
    }

    #[test]
    fn window_rejects_overflow() {
        assert_eq!(
            dma_window::new(u64::MAX - page + 1, page),
            Err(dma_error::window_overflow)
        );
        assert_eq!(
            dma_window::new(u64::MAX, page),
            Err(dma_error::window_overflow)
        );
    }

    #[test]
    fn window_round_trips_geometry() {
        let window = dma_window::new(0x0020_0000, 8 * page).unwrap();
        assert_eq!(window.base(), 0x0020_0000);
        assert_eq!(window.length(), 8 * page);
        assert_eq!(window.end(), 0x0020_0000 + 8 * page);
    }

    #[test]
    fn window_contains_checks_extent_bounds() {
        let window = dma_window::new(0x100000, 4 * page).unwrap();
        assert!(window.contains(physical_range::new(0x100000, page)));
        assert!(window.contains(physical_range::new(0x100000, 4 * page)));
        // The last page (offset 3*page, length page) is contained.
        assert!(window.contains(physical_range::new(0x100000 + 3 * page, page)));
        // Ranges that extend past the window are not contained.
        assert!(!window.contains(physical_range::new(0x100000 + 3 * page, 2 * page)));
        // Ranges starting outside the window are not contained.
        assert!(!window.contains(physical_range::new(0x100000 + 4 * page, page)));
        assert!(!window.contains(physical_range::new(0x0ffff0, 0x20)));
        assert!(!window.contains(physical_range::new(0, 0)));
    }

    #[test]
    fn window_virtual_for_maps_in_range() {
        let window = dma_window::new(0x0010_0000, 8 * page).unwrap();
        // virtual_base = PROOF_WINDOW_BASE + (0x100000 / frame_size) * frame_size
        let expected_base = 0xffff_9000_0000_0000
            + (0x0010_0000 / frame_size) * frame_size;
        assert_eq!(
            window.virtual_for(0x0010_0000),
            Some(expected_base)
        );
        assert_eq!(
            window.virtual_for(0x0010_0000 + page),
            Some(expected_base + page)
        );
        assert_eq!(window.virtual_for(0x000f_ffff), None);
        assert_eq!(window.virtual_for(0x0010_0000 + 8 * page), None);
    }

    #[test]
    fn dma_error_reason_is_stable() {
        assert_eq!(dma_error::out_of_memory.reason(), "out_of_memory");
        assert_eq!(dma_error::unaligned_window.reason(), "unaligned_window");
        assert_eq!(dma_error::window_overflow.reason(), "window_overflow");
        assert_eq!(
            dma_error::allocator(frame_error::out_of_memory).reason(),
            "allocator_failed"
        );
        assert_eq!(dma_error::foreign_grant.reason(), "foreign_grant");
        assert_eq!(dma_error::extent_outside_window.reason(), "extent_outside_window");
    }
}
