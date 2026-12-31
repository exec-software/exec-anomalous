// Virtio-rng device driver: the entropy source. Uses the virtio transport
// core (ADR 0395) for PCI capability parsing and virtqueue allocation, and
// adds the virtio-rng protocol on top: a single "receive" virtqueue on which
// the device places random bytes into device-written buffers.
//
// This module is the bus-and-protocol layer. It enables nothing on its own —
// a driver supplies device quiescence and the caller supplies the PCI function
// and DMA window. The module reports, computes, and fails closed.
// Device MMIO regions require uncached/write-combining mappings from the
// device-region mapping authority (ADR 0396).
#![allow(dead_code)]

//! Virtio-rng device driver.
//!
//! This module implements the virtio-rng protocol (virtio 1.0, section "4.4
//! Entropy device"). It turns a virtio-rng device identified by device ID
//! `virtio_rng_device` into a source of cryptographically useful random bytes.
//!
//! ## Architecture
//!
//! The driver is split into two layers:
//!
//! 1. **Protocol layer** — pure functions that encode descriptor chains for
//!    random data requests. These operate on `virtqueue_grant` slices directly,
//!    following the same pattern as `virtio_blk`'s `encode_*` and
//!    `push_descriptor_chain` functions.
//!
//! 2. **Device layer** — a `virtio_rng_driver` that owns a virtqueue grant,
//!    programs its descriptor table address into the device's common config,
//!    and enables the queue.
//!
//! ## Protocol
//!
//! Virtio-rng uses a single virtqueue (`virtio_rng_queue` = 0, the "receive"
//! queue). The protocol is the simplest in the virtio family:
//!
//! ```text
//!   driver adds a device-write buffer to the available ring
//!   → notify the device
//!   → device fills the buffer with random bytes, writes completion
//!   → driver reads used ring to learn how many bytes were produced
//! ```
//!
//! There is no device-specific configuration space — the device's capabilities
//! are discovered solely through the PCI capability list parsed by the transport.

use crate::arch::x86_64::virtio::{
    virtio_device, virtio_error, virtio_mapped_config, virtqueue_grant, vring_avail_elem_size,
    vring_desc_entry, vring_desc_flags_write, vring_desc_size, vring_used_elem_size,
};

/// Virtio device ID for virtio-rng (virtio 1.0, device type 4, transitional ID
/// 0x1004).
pub(crate) const virtio_rng_device: u16 = 0x1004;

/// The virtqueue index virtio-rng uses. The device has exactly one queue.
pub(crate) const virtio_rng_queue: u16 = 0;

/// Calculate the total number of descriptor entries that fit in the allocated
/// virtqueue grant.
pub(crate) const fn max_descriptors_in_queue(descriptor_count: u16) -> usize {
    descriptor_count as usize
}

/// Encode a single device-write descriptor into the virtqueue grant.
///
/// The descriptor points to `buffer_physical` (a DMA-reachable address) with
/// `length` bytes, and sets the `vring_desc_flags_write` flag so the device
/// writes random bytes into the buffer. No `next` flag is set (single-element
/// chain).
///
/// Returns the descriptor index that was written, or `None` if the queue is
/// full or the buffer is too small.
pub(crate) fn encode_rng_request(
    grant: &mut virtqueue_grant,
    descriptor_index: usize,
    buffer_physical: u64,
    length: u32,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if descriptor_index >= max {
        return None;
    }

    let desc_entry = vring_desc_entry {
        addr: buffer_physical,
        len: length,
        flags: vring_desc_flags_write, // device writes random bytes
        next: 0,
    };

    // Write the descriptor into the ring (descriptor table starts at the grant's
    // offset 0).
    let desc_base = descriptor_index * vring_desc_size;
    if desc_base + vring_desc_size > grant.total_length() {
        return None;
    }

    let entry_bytes: [u8; 16] = core::array::from_fn(|j| {
        let p = &desc_entry as *const vring_desc_entry as *const u8;
        unsafe { *p.add(j) }
    });
    grant[desc_base..desc_base + vring_desc_size].copy_from_slice(&entry_bytes);

    Some(descriptor_index)
}

/// Push a descriptor chain to the available ring.
///
/// Adds the head descriptor index to the available ring's `ring[]` array and
/// increments the available index. The actual device notification (MMIO write
/// to notify register) happens in the device layer that wraps the common config.
///
/// Returns `true` if the chain was pushed successfully, or `false` if the
/// available ring is full.
pub(crate) fn push_descriptor_chain(
    grant: &mut virtqueue_grant,
    head_index: usize,
    _windex: u16,
) -> bool {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if max == 0 {
        return false;
    }

    let desc_table_size = max * vring_desc_size;
    // Descriptor table is aligned to vring_align (4096), per virtqueue_size().
    let avail_offset = (desc_table_size + 4095) & !4095;

    // Available ring: bytes 0-1 = flags, 2-3 = idx, 4+ = ring[0], ring[1], ...
    let ring_array_offset = avail_offset + 4; // skip flags + idx

    // Read the current available index.
    let idx_offset = avail_offset + 2;
    if idx_offset + 2 > grant.total_length() {
        return false;
    }
    let current_idx = u16::from_le_bytes([grant[idx_offset], grant[idx_offset + 1]]);

    // Check for ring full (available index would wrap past descriptor count).
    if usize::from(current_idx) >= max {
        return false;
    }

    // Write the head descriptor index into the available ring.
    let ring_entry_offset = ring_array_offset + usize::from(current_idx) * 2;
    if ring_entry_offset + 2 > grant.total_length() {
        return false;
    }
    grant[ring_entry_offset..ring_entry_offset + 2]
        .copy_from_slice(&(head_index as u16).to_le_bytes());

    // Increment the available index.
    let new_idx = current_idx.wrapping_add(1);
    grant[idx_offset..idx_offset + 2].copy_from_slice(&new_idx.to_le_bytes());

    true
}

/// Poll the used ring for a completion.
///
/// After the device processes a descriptor chain, it writes an entry to the
/// used ring. The driver compares the used ring's `idx` (which the device
/// advances) against the available ring's `idx` (which the driver advances
/// when pushing descriptors). If they differ, a completion is available.
///
/// Returns `Some((head_index, bytes_used))` if a completion is available,
/// or `None` if `used.idx == avail.idx` (no new completions).
///
/// Used ring layout (virtio 1.0):
///   offset 0: flags (u16)
///   offset 2: idx (u16) — device increments this when it completes a chain
///   offset 4: ring[0].id (u32)
///   offset 8: ring[0].len (u32)
///
/// Available ring layout:
///   offset 0: flags (u16)
///   offset 2: idx (u16) — driver increments when pushing a chain
///   offset 4: ring[0] (u16)
pub(crate) fn poll_completion(grant: &virtqueue_grant) -> Option<(usize, u32)> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if max == 0 {
        return None;
    }

    // Compute ring offsets within the grant, matching virtqueue_size().
    let desc_table_size = max * vring_desc_size;
    let avail_size = (3 * vring_avail_elem_size) + (max * vring_avail_elem_size);
    let avail_offset = (desc_table_size + 4095) & !4095;
    let used_offset = (avail_offset + avail_size + 4095) & !4095;

    // Bounds check both ring headers.
    if avail_offset + 4 > grant.total_length() || used_offset + 4 > grant.total_length() {
        return None;
    }

    // Read the available ring's idx (how many descriptors the driver has made
    // available).
    let avail_idx = u16::from_le_bytes([grant[avail_offset + 2], grant[avail_offset + 3]]);

    // Read the used ring's idx (how many chains the device has completed).
    let used_idx = u16::from_le_bytes([grant[used_offset + 2], grant[used_offset + 3]]);

    // If the device has completed everything the driver offered, nothing new.
    if used_idx == avail_idx {
        return None;
    }

    // The device completes chains in order. The newest completion is at
    // (used_idx - 1) % num.
    let ring_index = (used_idx.wrapping_sub(1) as usize) % max;
    let elem_offset = used_offset + 4 + (ring_index * vring_used_elem_size);
    if elem_offset + vring_used_elem_size > grant.total_length() {
        return None;
    }

    let elem_id = u32::from_le_bytes([
        grant[elem_offset],
        grant[elem_offset + 1],
        grant[elem_offset + 2],
        grant[elem_offset + 3],
    ]);
    let elem_len = u32::from_le_bytes([
        grant[elem_offset + 4],
        grant[elem_offset + 5],
        grant[elem_offset + 6],
        grant[elem_offset + 7],
    ]);

    Some((elem_id as usize, elem_len))
}

/// A virtio-rng device handle, ready to draw entropy.
///
/// The driver wraps a virtqueue grant and the device's mapped common
/// configuration. It allocates a receive virtqueue, programs its descriptor
/// table address into the device's common config, and enables the queue.
/// Random data is requested by adding a device-write buffer and notifying.
pub(crate) struct virtio_rng_driver {
    /// The device's mapped common configuration (for queue programming and
    /// notification).
    config: virtio_mapped_config,
    /// The receive virtqueue grant holding the descriptor, available, and used
    /// rings.
    queue: virtqueue_grant,
    /// Number of descriptors the queue was allocated with.
    descriptor_count: u16,
}

impl virtio_rng_driver {
    /// Construct a driver for a virtio-rng device.
    ///
    /// The caller provides the virtio device handle (from the transport core)
    /// and the mapped configuration. The driver allocates a receive virtqueue,
    /// programs its descriptor table address into the device's common config,
    /// and enables the queue.
    ///
    /// # Parameters
    ///
    /// * `device` — the virtio device handle from the transport core. Must
    ///   be a virtio-rng device (device ID 0x1004).
    /// * `mapped` — the device's mapped MMIO configuration, produced by
    ///   `map_virtio_config` in the platform probe.
    pub(crate) fn initialize(
        device: &mut virtio_device,
        mapped: virtio_mapped_config,
    ) -> Result<Self, virtio_error> {
        // Select queue 0 (the only queue virtio-rng uses).
        let queue_size = mapped.queue_max_descriptors().unwrap_or(128);
        let descriptor_count =
            queue_size.min(u16::try_from(max_descriptors_in_queue(u16::MAX)).unwrap_or(128));

        // Allocate the virtqueue from the device's DMA allocator.
        let queue = device.allocator().allocate(descriptor_count)?;

        // Program the queue addresses into the common config.
        // SAFETY: We have exclusive access to the device's register block and
        // the queue grant is fully initialized. The physical addresses we
        // write point to DMA-allocated memory covered by the grant.
        unsafe {
            mapped.select_queue(virtio_rng_queue);
            mapped.set_queue_addresses(
                queue.descriptor_base(),
                queue.available_base(),
                queue.used_base(),
            );
            mapped.enable_queue();
        }

        Ok(Self {
            config: mapped,
            queue,
            descriptor_count,
        })
    }

    /// Request random bytes from the device.
    ///
    /// Adds a single device-write buffer to the virtqueue, notifies the
    /// device, and polls for completion. Returns the number of bytes the
    /// device placed in the buffer, or `None` if no completion is available
    /// yet.
    ///
    /// The caller provides the physical address of a DMA buffer (writable by
    /// the device) and the number of bytes requested. The driver fills the
    /// buffer through the device and reports how many bytes were actually
    /// written (which may be fewer than requested if the device is slow to
    /// produce entropy).
    ///
    /// # Parameters
    ///
    /// * `buffer_physical` — guest-physical address of a DMA buffer the
    ///   device may write to. Must be at least `length` bytes.
    /// * `length` — number of bytes requested.
    pub(crate) fn request_bytes(&mut self, buffer_physical: u64, length: u32) -> Option<u32> {
        // Encode a single descriptor for the device-write buffer.
        let head = encode_rng_request(&mut self.queue, 0, buffer_physical, length)?;

        // Push the chain to the available ring.
        if !push_descriptor_chain(&mut self.queue, head, 0) {
            return None;
        }

        // Notify the device that a buffer is available on the queue.
        // SAFETY: The common config is mapped and we have exclusive access.
        unsafe {
            self.config.notify_queue(virtio_rng_queue);
        }

        // Spin-wait for the device to fill the buffer and signal completion.
        // In a real driver, this would yield or use an interrupt-driven model;
        // for bringup, a bounded busy-wait is sufficient.
        for _ in 0..1_000_000u32 {
            if let Some((_id, len)) = poll_completion(&self.queue) {
                return Some(len);
            }
        }

        None
    }

    /// The device's mapped common configuration.
    pub(crate) fn config(&self) -> &virtio_mapped_config {
        &self.config
    }

    /// The number of descriptors in the virtqueue.
    pub(crate) fn descriptor_count(&self) -> u16 {
        self.descriptor_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtio_rng_device_id_is_0x1004() {
        assert_eq!(virtio_rng_device, 0x1004);
    }

    #[test]
    fn virtio_rng_queue_index_is_zero() {
        assert_eq!(virtio_rng_queue, 0);
    }

    #[test]
    fn max_descriptors_in_queue_returns_input() {
        assert_eq!(max_descriptors_in_queue(0), 0);
        assert_eq!(max_descriptors_in_queue(1), 1);
        assert_eq!(max_descriptors_in_queue(128), 128);
        assert_eq!(max_descriptors_in_queue(65535), 65535);
    }
}
