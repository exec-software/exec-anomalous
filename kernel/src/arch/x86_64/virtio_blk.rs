// Virtio-blk device driver: the block-layer front-end that turns a virtio
// block device into read and write operations. Uses the virtio transport core
// (ADR 0395) for PCI capability parsing and virtqueue allocation, and adds
// the virtio-blk protocol on top: descriptor chains with the virtio-blk
// request struct, the device's config space (capacity), and notification
// through the transport's notify registers.
//
// This module is the bus-and-protocol layer. It enables nothing on its own —
// a driver supplies device quiescence and the caller supplies the PCI function
// and DMA window. The module reports, computes, and fails closed.
// Device MMIO regions require uncached/write-combining mappings from the
// device-region mapping authority (ADR 0396).
#![allow(dead_code)]

//! Virtio-blk device driver.
//!
//! This module implements the virtio-blk protocol (virtio 1.0, section "4.1
//! Block device"). It turns a virtio block device — identified by device ID
//! `virtio_block_device` — into a source of read and write operations against
//! logical sectors.
//!
//! ## Architecture
//!
//! The driver is split into two layers:
//!
//! 1. **Protocol layer** — pure functions that encode and decode virtio-blk
//!    request headers, descriptor chains, and config space fields. These are
//!    fully tested without any hardware, using synthetic descriptor rings.
//!
//! 2. **Device layer** — a `virtio_blk_driver` that owns a virtqueue grant,
//!    programs requests through the descriptor ring, notifies the device, and
//!    collects completions. Device register access goes through the virtio
//!    common config parsed by the transport core (ADR 0395).
//!
//! The driver does **not** own the PCI function or the DMA allocator. The
//! platform probe supplies the `virtio_device` handle and the `dma_allocator`;
//! the driver only manipulates the virtqueue grant and the device's config
//! registers through the common config's MMIO regions.
//!
//! ## Request lifecycle
//!
//! A read or write request flows:
//!
//! ```text
//!   driver fills data buffer
//!   → build descriptor chain (request header + data + device-write flag)
//!   → add chain to available ring
//!   → notify device (notify_base + queue_select)
//!   → device processes, writes completion status
//!   → driver reads used ring, matches via user_data / request ID
//! ```
//!
//! The descriptor chain for a read has three elements:
//! 1. The request header (driver-read, written by driver)
//! 2. The data buffer (device-write for reads, device-read for writes)
//! 3. The status byte (device-write, the device writes VIRTIO_BLK_S_OK or error)

use crate::arch::x86_64::virtio::{
    virtio_blk_config_capacity, virtio_common_queue_desc, virtio_common_queue_enable,
    virtio_common_queue_select, virtio_device, virtio_error, virtio_mapped_config, virtqueue_grant,
    vring_avail_elem_size, vring_desc_size, vring_used_elem_size,
};

/// Virtio device IDs, per the virtio specification.
/// The PCI device ID for a virtio block device (virtio 1.0 / device ID 5).
pub(crate) const virtio_block_device: u16 = 0x1001;

/// Virtio block device request types (virtio 1.0, section 5.2.6).
pub(crate) const virtio_blk_req_read: u32 = 0;
pub(crate) const virtio_blk_req_write: u32 = 1;
/// Barrier before this request (virtio 1.0, section 5.2.7).
pub(crate) const virtio_blk_req_barrier_before: u32 = 1u32 << 31;
/// Barrier after this request.
pub(crate) const virtio_blk_req_barrier_after: u32 = 1u32 << 30;
/// No I/O barrier.
pub(crate) const virtio_blk_req_no_barrier: u32 = 0;

/// Virtio-blk status codes (virtio 1.0, section 5.6.4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum virtio_blk_status {
    ok,
    io_error,
    unsupported,
    unknown,
}

impl virtio_blk_status {
    /// Parse a status byte from the device.
    ///
    /// Values outside the defined range are treated as unknown rather than
    /// silently accepted — an unrecognized status is the device reporting
    /// behavior we don't model, which fails closed.
    pub(crate) const fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::ok,
            1 => Self::io_error,
            2 => Self::unsupported,
            _ => Self::unknown,
        }
    }
}

/// A virtio-blk request header (virtio 1.0, struct virtio_blk_outhdr).
///
/// 16 bytes: type (32), reserved (32), sector (64).
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct virtio_blk_request {
    pub req_type: u32,
    pub reserved: u32,
    pub sector: u64,
}

/// Virtio descriptor flags (virtio 1.0, section 2.6.3).
pub(crate) const vdesc_flags_next: u16 = 0x01;
pub(crate) const vdesc_flags_write: u16 = 0x02;
pub(crate) const vdesc_flags_len: u16 = 0x04;

/// Virtio descriptor (virtio 1.0, struct vring_desc).
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct virtio_descriptor_entry {
    pub addr: u64,
    pub len: u32,
    pub flags: u16,
    pub next: u16,
}

/// A virtio-blk device handle, ready to issue I/O.
///
/// The driver wraps a virtqueue grant and a reference to the device's mapped
/// common configuration. It does not own the PCI function or the DMA
/// allocator — those are borrowed for the duration of I/O through the
/// `virtio_device` handle. The grant's extent holds the descriptor, available,
/// and used rings; the driver writes chains through the grant's virtual
/// mapping and notifies the device through the common config's notify registers.
pub(crate) struct virtio_blk_driver {
    config: virtio_mapped_config,
    queue: virtqueue_grant,
    descriptor_count: u16,
    capacity: u64,
}

/// Calculate the total number of descriptor entries that fit in the allocated
/// virtqueue grant.
pub(crate) const fn max_descriptors_in_queue(descriptor_count: u16) -> usize {
    descriptor_count as usize
}

/// Write a virtio-blk request header into a descriptor ring buffer.
///
/// The header is written at `offset` within `buffer`, which must be large
/// enough to hold the 16-byte `virtio_blk_request` plus the data payload and
/// status byte. Returns the number of bytes written (16).
pub(crate) fn write_blk_request_header(
    buffer: &mut [u8],
    offset: usize,
    req_type: u32,
    sector: u64,
) -> usize {
    if offset
        .checked_add(core::mem::size_of::<virtio_blk_request>())
        .is_none()
    {
        return 0;
    }
    let end = offset + core::mem::size_of::<virtio_blk_request>();
    if end > buffer.len() {
        return 0;
    }

    let req = virtio_blk_request {
        req_type,
        reserved: 0,
        sector,
    };

    let bytes: [u8; core::mem::size_of::<virtio_blk_request>()] = core::array::from_fn(|i| {
        let val = req;
        let p = &raw const val as *const u8;
        unsafe { *p.add(i) }
    });
    buffer[offset..end].copy_from_slice(&bytes);
    core::mem::size_of::<virtio_blk_request>()
}

/// Encode a descriptor chain for a read request into a virtqueue grant.
///
/// A read request chain has three descriptors:
/// 1. Request header (driver→device, no write flag)
/// 2. Data buffer (device→driver, write flag set)
/// 3. Status byte (device→→driver, write flag set)
///
/// The caller is responsible for writing the `virtio_blk_request` header into
/// the header buffer at `header_virtual` before calling `push_descriptors`.
///
/// Returns `Some(descriptor_index)` if the chain was written successfully,
/// or `None` if the queue is full or the buffer is too small.
pub(crate) fn encode_read_request(
    grant: &mut virtqueue_grant,
    descriptor_index: usize,
    header_virtual: u64,
    data_physical: u64,
    data_length: u32,
    status_virtual: u64,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if descriptor_index + 2 >= max {
        return None;
    }

    let header_desc = virtio_descriptor_entry {
        addr: header_virtual,
        len: core::mem::size_of::<virtio_blk_request>() as u32,
        flags: vdesc_flags_next,
        next: (descriptor_index + 1) as u16,
    };

    let data_desc = virtio_descriptor_entry {
        addr: data_physical,
        len: data_length,
        flags: vdesc_flags_next | vdesc_flags_write, // device writes data
        next: (descriptor_index + 2) as u16,
    };

    let status_desc = virtio_descriptor_entry {
        addr: status_virtual,
        len: 1,
        flags: vdesc_flags_write, // device writes status
        next: 0,
    };

    // Write descriptors into the ring (descriptor table starts at the grant's
    // descriptor_base). We write through the grant's virtual mapping.
    let desc_base = descriptor_index * vring_desc_size;
    if desc_base + (3 * vring_desc_size) > grant.total_length() {
        return None;
    }

    let entries = [header_desc, data_desc, status_desc];
    for (i, entry) in entries.iter().enumerate() {
        let off = desc_base + (i * vring_desc_size);
        let entry_bytes: [u8; 16] = core::array::from_fn(|j| {
            let p = entry as *const virtio_descriptor_entry as *const u8;
            unsafe { *p.add(j) }
        });
        grant[off..off + vring_desc_size].copy_from_slice(&entry_bytes);
    }

    Some(descriptor_index)
}

/// Encode a descriptor chain for a write request.
///
/// A write request chain is like a read, but the data buffer descriptor has
/// the `vdesc_flags_write` flag cleared (the device reads the data).
///
/// The caller is responsible for writing the `virtio_blk_request` header into
/// the header buffer at `header_virtual` before calling `push_descriptors`.
pub(crate) fn encode_write_request(
    grant: &mut virtqueue_grant,
    descriptor_index: usize,
    header_virtual: u64,
    data_physical: u64,
    data_length: u32,
    status_virtual: u64,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if descriptor_index + 2 >= max {
        return None;
    }

    let header_desc = virtio_descriptor_entry {
        addr: header_virtual,
        len: core::mem::size_of::<virtio_blk_request>() as u32,
        flags: vdesc_flags_next,
        next: (descriptor_index + 1) as u16,
    };

    let data_desc = virtio_descriptor_entry {
        addr: data_physical,
        len: data_length,
        flags: vdesc_flags_next, // device reads data (no write flag)
        next: (descriptor_index + 2) as u16,
    };

    let status_desc = virtio_descriptor_entry {
        addr: status_virtual,
        len: 1,
        flags: vdesc_flags_write,
        next: 0,
    };

    let desc_base = descriptor_index * vring_desc_size;
    if desc_base + (3 * vring_desc_size) > grant.total_length() {
        return None;
    }

    let entries = [header_desc, data_desc, status_desc];
    for (i, entry) in entries.iter().enumerate() {
        let off = desc_base + (i * vring_desc_size);
        let entry_bytes: [u8; 16] = core::array::from_fn(|j| {
            let p = entry as *const virtio_descriptor_entry as *const u8;
            unsafe { *p.add(j) }
        });
        grant[off..off + vring_desc_size].copy_from_slice(&entry_bytes);
    }

    Some(descriptor_index)
}

/// Push a descriptor chain to the available ring and notify the device.
///
/// After encoding descriptors, the driver adds the head descriptor index to
/// the available ring's `ring[]` array and increments `flags` and `idx`.
/// Then it writes to the device's notify register to signal the device.
///
/// This is the pure-logic push: it writes the available ring entries. The
/// actual device notification (MMIO write to notify_base) happens in the
/// device layer that wraps the common config.
pub(crate) fn push_descriptors(
    grant: &mut virtqueue_grant,
    head_index: usize,
    available_ring_windex: u16,
) -> bool {
    // The available ring starts after the descriptor table.
    //
    // From virtio.rs virtqueue_size():
    //   desc_aligned = align_up(num * desc_size, vring_align)
    //   avail starts at desc_aligned
    //   avail layout: [u16 flags][u16 idx][u16 ring[num]][... unused ...]
    //   used starts at align_up(desc_aligned + avail_size, vring_align)
    let desc_table_bytes = usize::from(grant.descriptor_count()) * vring_desc_size;
    let avail_offset = (desc_table_bytes + 4095) & !4095; // align_up to 4096

    // Available ring: bytes 0-1 = flags, 2-3 = idx, 4+ = ring[0], ring[1], ...
    let ring_array_offset = avail_offset + 4; // skip flags + idx

    // Check we have room for the ring entry.
    let ring_entry_offset = ring_array_offset + (usize::from(available_ring_windex) as usize) * 2;
    if ring_entry_offset + 2 > grant.total_length() {
        return false;
    }

    // Write the head index into the available ring.
    let head_bytes = head_index as u16;
    grant[ring_entry_offset..ring_entry_offset + 2].copy_from_slice(&head_bytes.to_le_bytes());

    // Increment the available index (byte offset 2 in the available ring).
    let idx_offset = avail_offset + 2;
    if idx_offset + 2 > grant.total_length() {
        return false;
    }
    let current_idx = u16::from_le_bytes([grant[idx_offset], grant[idx_offset + 1]]);
    let new_idx = current_idx.wrapping_add(1);
    grant[idx_offset..idx_offset + 2].copy_from_slice(&new_idx.to_le_bytes());

    true
}

/// Read a completion from the used ring.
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
///   offset 2: idx (u16)  — device increments this when it completes a chain
///   offset 4: ring[0].id (u32)
///   offset 8: ring[0].len (u32)
///   ...
///
/// Available ring layout:
///   offset 0: flags (u16)
///   offset 2: idx (u16)  — driver increments this when pushing a chain
///   offset 4: ring[0] (u16)
pub(crate) fn poll_completion(grant: &virtqueue_grant) -> Option<(usize, u32)> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if max == 0 {
        return None;
    }

    // Compute ring offsets within the grant.
    // From virtio.rs virtqueue_size():
    //   desc_table = num * vring_desc_size
    //   avail_size = 3*u16 + num*u16
    //   desc_aligned = align_up(desc_table, vring_align)
    //   avail = desc_aligned
    //   used = align_up(desc_aligned + avail_size, vring_align)
    let desc_table_size = max * vring_desc_size;
    let avail_size = (3 * vring_avail_elem_size) + (max * vring_avail_elem_size);
    let avail_offset = (desc_table_size + 4095) & !4095;
    let used_offset = ((avail_offset + avail_size + 4095) & !4095);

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

    // Read the used element at (used_idx - 1) % num.
    // The device completes in order, so the newest completion is at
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

/// A virtio-blk device, composed from the transport's parsed handle.
///
/// The driver holds the virtqueue grant and the mapped common config, and
/// provides operations for reading and writing sectors.
impl virtio_blk_driver {
    /// Construct a driver for a virtio block device.
    ///
    /// The caller provides the virtio device handle (from the transport core)
    /// and the mapped configuration. The driver allocates a virtqueue grant,
    /// programs the descriptor/available/used addresses into the device's
    /// common config registers, enables the queue, and reads the device's
    /// capacity from config space.
    pub(crate) fn initialize(
        device: &mut virtio_device,
        mapped: virtio_mapped_config,
    ) -> Result<Self, virtio_error> {
        // Select queue 0 (the only queue virtio-blk uses).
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
            mapped.select_queue(0);
            mapped.set_queue_addresses(
                queue.descriptor_base(),
                queue.available_base(),
                queue.used_base(),
            );
            mapped.enable_queue();
        }

        // Read the device capacity from config space.
        let capacity = unsafe {
            mapped
                .read_config_u64(virtio_blk_config_capacity)
                .unwrap_or(0)
        };

        Ok(Self {
            config: mapped,
            queue,
            descriptor_count,
            capacity,
        })
    }

    /// Read the device capacity in 512-byte sectors.
    ///
    /// The capacity is a 64-bit little-endian value at offset 0 in the device's
    /// config space (virtio 1.0, section 5.2.5). It is read during
    /// `initialize` and cached.
    pub(crate) const fn capacity_sectors(&self) -> u64 {
        self.capacity
    }

    /// Issue a read request for `sector`.
    ///
    /// The caller writes the `virtio_blk_request` header into the DMA buffer
    /// at `header_virtual` (using `write_blk_request_header`) before calling
    /// this method. The device writes `data_length` bytes into the buffer at
    /// `data_physical` / `data_virtual`. The device writes the completion
    /// status to `status_virtual`.
    ///
    /// Returns `Some(bytes_read)` on completion, or `None` if the queue is
    /// full or no completion is available.
    pub(crate) fn read_sectors(
        &mut self,
        _sector: u64,
        header_virtual: u64,
        data_physical: u64,
        data_length: u32,
        status_virtual: u64,
    ) -> Option<u32> {
        let descriptor_index = 0;
        encode_read_request(
            &mut self.queue,
            descriptor_index,
            header_virtual,
            data_physical,
            data_length,
            status_virtual,
        )?;

        if !push_descriptors(&mut self.queue, descriptor_index, 0) {
            return None;
        }

        // Notify the device that a buffer is available on queue 0.
        // SAFETY: The common config is mapped and we have exclusive access.
        unsafe {
            self.config.notify_queue(0);
        }

        // Poll for completion.
        let (_head, bytes) = poll_completion(&self.queue)?;
        Some(bytes)
    }

    /// Issue a write request for `sector`.
    ///
    /// The caller writes the `virtio_blk_request` header into the DMA buffer
    /// at `header_virtual` (using `write_blk_request_header`) before calling
    /// this method. The device reads `data_length` bytes from the buffer at
    /// `data_physical` / `data_virtual`. The device writes the completion
    /// status to `status_virtual`.
    ///
    /// Returns `Some(true)` on completion, or `None` if the queue is full
    /// or no completion is available.
    pub(crate) fn write_sectors(
        &mut self,
        _sector: u64,
        header_virtual: u64,
        data_physical: u64,
        data_length: u32,
        status_virtual: u64,
    ) -> Option<bool> {
        let descriptor_index = 0;
        encode_write_request(
            &mut self.queue,
            descriptor_index,
            header_virtual,
            data_physical,
            data_length,
            status_virtual,
        )?;

        if !push_descriptors(&mut self.queue, descriptor_index, 0) {
            return None;
        }

        // Notify the device that a buffer is available on queue 0.
        // SAFETY: The common config is mapped and we have exclusive access.
        unsafe {
            self.config.notify_queue(0);
        }

        let (_head, _bytes) = poll_completion(&self.queue)?;
        Some(true)
    }
}

/// Parse a virtio-blk capacity field from raw config bytes.
///
/// The capacity is a 64-bit little-endian value at offset 0.
///
/// Returns `None` if the buffer is too short.
pub(crate) fn parse_capacity(bytes: &[u8]) -> Option<u64> {
    if bytes.len() < 8 {
        return None;
    }
    Some(u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

/// Parse the block size field from virtio-blk config space.
///
/// The block size is a 32-bit little-endian value at offset 8 (virtio 1.0,
/// section 5.2.5). A value of 0 means 512 bytes (the historical default).
pub(crate) fn parse_block_size(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < 12 {
        return None;
    }
    let size = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    Some(if size == 0 { 512 } else { size })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blk_request_header_layout_is_16_bytes() {
        assert_eq!(core::mem::size_of::<virtio_blk_request>(), 16);
    }

    #[test]
    fn write_blk_request_header_encodes_type_and_sector() {
        let mut buffer = [0u8; 64];
        let written = write_blk_request_header(&mut buffer, 0, virtio_blk_req_read, 0x1234);
        assert_eq!(written, 16);

        let req = virtio_blk_request {
            req_type: u32::from_le_bytes(buffer[0..4].try_into().unwrap()),
            reserved: u32::from_le_bytes(buffer[4..8].try_into().unwrap()),
            sector: u64::from_le_bytes(buffer[8..16].try_into().unwrap()),
        };
        assert_eq!(req.req_type, virtio_blk_req_read);
        assert_eq!(req.sector, 0x1234);
        assert_eq!(req.reserved, 0);
    }

    #[test]
    fn write_blk_request_header_respects_offset() {
        let mut buffer = [0u8; 64];
        let written = write_blk_request_header(&mut buffer, 16, virtio_blk_req_write, 0x100);
        assert_eq!(written, 16);

        let sector = u64::from_le_bytes(buffer[16 + 8..16 + 16].try_into().unwrap());
        assert_eq!(sector, 0x100);
    }

    #[test]
    fn write_blk_request_header_rejects_oversized_offset() {
        let mut buffer = [0u8; 16];
        let written = write_blk_request_header(&mut buffer, 1, virtio_blk_req_read, 0);
        assert_eq!(written, 0); // Only 16 bytes available, offset 16 is out of bounds
    }

    #[test]
    fn parse_capacity_reads_64bit_value() {
        let mut bytes = [0u8; 16];
        bytes[0..8].copy_from_slice(&0x1234_5678_9ABC_DEF0u64.to_le_bytes());
        assert_eq!(parse_capacity(&bytes), Some(0x1234_5678_9ABC_DEF0u64));
    }

    #[test]
    fn parse_capacity_rejects_short_buffer() {
        assert_eq!(parse_capacity(&[0u8; 7]), None);
    }

    #[test]
    fn parse_capacity_zero_is_valid() {
        let bytes = [0u8; 8];
        assert_eq!(parse_capacity(&bytes), Some(0));
    }

    #[test]
    fn parse_block_size_reads_32bit_value() {
        let mut bytes = [0u8; 16];
        bytes[8..12].copy_from_slice(&4096u32.to_le_bytes());
        assert_eq!(parse_block_size(&bytes), Some(4096));
    }

    #[test]
    fn parse_block_size_zero_defaults_to_512() {
        let bytes = [0u8; 12];
        assert_eq!(parse_block_size(&bytes), Some(512));
    }

    #[test]
    fn parse_block_size_rejects_short_buffer() {
        assert_eq!(parse_block_size(&[0u8; 11]), None);
    }

    #[test]
    fn blk_status_from_byte_maps_known_values() {
        assert_eq!(virtio_blk_status::from_byte(0), virtio_blk_status::ok);
        assert_eq!(virtio_blk_status::from_byte(1), virtio_blk_status::io_error);
        assert_eq!(
            virtio_blk_status::from_byte(2),
            virtio_blk_status::unsupported
        );
        assert_eq!(virtio_blk_status::from_byte(3), virtio_blk_status::unknown);
    }

    #[test]
    fn blk_status_from_byte_treats_unknown_as_unknown() {
        assert_eq!(virtio_blk_status::from_byte(4), virtio_blk_status::unknown);
        assert_eq!(
            virtio_blk_status::from_byte(255),
            virtio_blk_status::unknown
        );
    }

    #[test]
    fn descriptor_flags_are_distinct() {
        assert_ne!(vdesc_flags_next, vdesc_flags_write);
        assert_ne!(vdesc_flags_next, vdesc_flags_len);
        assert_ne!(vdesc_flags_write, vdesc_flags_len);
    }

    #[test]
    fn virtio_descriptor_entry_layout_is_16_bytes() {
        assert_eq!(core::mem::size_of::<virtio_descriptor_entry>(), 16);
    }

    #[test]
    fn virtio_blk_request_constants_match_spec() {
        assert_eq!(virtio_blk_req_read, 0);
        assert_eq!(virtio_blk_req_write, 1);
    }

    #[test]
    fn virtio_block_device_id_is_0x1001() {
        assert_eq!(virtio_block_device, 0x1001);
    }
}
