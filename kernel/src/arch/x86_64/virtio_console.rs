//! Virtio-console device driver (virtio 1.0, section 5.3, "Console device").
//!
//! The virtio-console device is a simple character-mode serial console. It
//! exposes two virtqueues:
//!
//! - Queue 0 (console receive): the driver adds empty buffers; the device
//!   fills them with incoming console data (host→driver, device-write).
//! - Queue 1 (console transmit): the driver adds buffers containing data to
//!   send to the host; the device reads them (driver→host, device-read).
//!
//! Both queues use single-buffer descriptor chains (no request header, unlike
//! virtio-blk). The driver programs a buffer, notifies, and polls for completion.
//!
//! The console device has no required config-space fields for basic operation.
//! Multiport configuration (ports, hot-plug) uses extended config fields that
//! this driver does not implement — it handles a single console port, which is
//! sufficient for kernel serial console bringup.
//!
//! Device discovery: the platform probe (ADR 0395/0396) identifies console
//! devices by PCI device ID 0x1003 and maps their BARs. This driver is
//! instantiated per console device and initialized through
//! `virtio_console_driver::initialize`.

use crate::arch::x86_64::virtio::{
    virtio_device, virtio_error, virtio_mapped_config, vring_avail_elem_size, vring_desc_size,
    vring_used_elem_size,
};

/// The PCI device ID for a virtio console device (virtio 1.0, device ID 3).
pub(crate) const virtio_console_device: u16 = 0x1003;

/// Virtio console receive queue index (guest reads data written by the host).
///
/// Descriptors on this queue are device-write: the host fills the buffer and
/// the guest reads the result after completion.
pub(crate) const virtio_console_rx_queue: u16 = 0;

/// Virtio console transmit queue index (guest sends data to the host).
///
/// Descriptors on this queue are device-read: the guest fills the buffer and
/// the host consumes it after notification.
pub(crate) const virtio_console_tx_queue: u16 = 1;

/// The maximum number of descriptor entries in a virtqueue for this driver.
///
/// Returns `descriptor_count` unchanged, matching the pattern in virtio-blk
/// and virtio-rng. The actual allocation count is clamped by the device's
/// reported `queue_max_descriptors`.
pub(crate) const fn max_descriptors_in_queue(descriptor_count: u16) -> usize {
    descriptor_count as usize
}

/// Encode a single-buffer descriptor for a console virtqueue.
///
/// Console queues use flat data buffers — no request header (unlike
/// virtio-blk's `virtio_blk_request`). The descriptor points directly at the
/// data buffer, with the `write` flag set if the device will fill it.
///
/// Returns `Some(descriptor_index)` if the descriptor was written, or `None`
/// if the index is out of bounds for the queue's capacity.
///
/// # Parameters
///
/// * `grant` — the virtqueue grant to write into.
/// * `descriptor_index` — which descriptor slot to write (0 is the head).
/// * `buffer_physical` — guest-physical address of the data buffer.
/// * `length` — number of bytes in the buffer.
/// * `device_write` — `true` if the device writes to the buffer (RX queue),
///   `false` if the device reads from it (TX queue).
pub(crate) fn encode_console_request(
    grant: &mut crate::arch::x86_64::virtio::virtqueue_grant,
    descriptor_index: usize,
    buffer_physical: u64,
    length: u32,
    device_write: bool,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if descriptor_index >= max {
        return None;
    }

    let flags = if device_write {
        crate::arch::x86_64::virtio::vring_desc_flags_write
    } else {
        0
    };

    let desc = crate::arch::x86_64::virtio::vring_desc_entry {
        addr: buffer_physical,
        len: length,
        flags,
        next: 0,
    };

    let desc_offset = descriptor_index * vring_desc_size;
    if desc_offset + vring_desc_size > grant.total_length() {
        return None;
    }

    // Serialize the descriptor entry into little-endian bytes and write it
    // through the grant's virtual mapping.
    let bytes: [u8; 16] = core::array::from_fn(|i| {
        let p = &desc as *const crate::arch::x86_64::virtio::vring_desc_entry as *const u8;
        unsafe { *p.add(i) }
    });
    grant[desc_offset..desc_offset + vring_desc_size].copy_from_slice(&bytes);

    Some(descriptor_index)
}

/// Push a descriptor to the available ring and advance the ring index.
///
/// After encoding a descriptor chain, the driver adds the head descriptor
/// index to the available ring's `ring[]` array at the current write
/// position, then increments the available ring's `idx`. This is the
/// pure-logic push — actual device notification (MMIO write to notify_base)
/// happens in the device layer that wraps the common config.
///
/// Returns `true` if the push succeeded, or `false` if the queue is full
/// (the write position has caught up to the read position).
///
/// # Parameters
///
/// * `grant` — the virtqueue grant to push into.
/// * `head_index` — the descriptor index of the chain's head.
/// * `ring_windex` — which slot in the available ring's `ring[]` to use.
pub(crate) fn push_to_available_ring(
    grant: &mut crate::arch::x86_64::virtio::virtqueue_grant,
    head_index: usize,
    ring_windex: u16,
) -> bool {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if max == 0 {
        return false;
    }

    // Compute the available ring offset within the grant.
    // Layout (matching virtio.rs virtqueue_size):
    //   desc_table = num * vring_desc_size
    //   avail = align_up(desc_table, vring_align)
    //   avail layout: [u16 flags][u16 idx][u16 ring[num]][...unused...]
    //   used = align_up(avail + avail_size, vring_align)
    let desc_table_size = max * vring_desc_size;
    let avail_size = (3 * vring_avail_elem_size) + (max * vring_avail_elem_size);
    let avail_offset = (desc_table_size + 4095) & !4095;
    let used_offset = (avail_offset + avail_size + 4095) & !4095;

    // Bounds-check: we need room for the available ring header (4 bytes) and
    // the ring entry we're about to write.
    let ring_array_offset = avail_offset + 4;
    let ring_entry_offset = ring_array_offset + (usize::from(ring_windex) as usize) * 2;
    if ring_entry_offset + 2 > grant.total_length() {
        return false;
    }

    // Check we also have the used ring header.
    if used_offset + 4 > grant.total_length() {
        return false;
    }

    // Read the current available idx and used idx.
    let avail_idx = u16::from_le_bytes([grant[avail_offset + 2], grant[avail_offset + 3]]);
    let used_idx = u16::from_le_bytes([grant[used_offset + 2], grant[used_offset + 3]]);

    // If the device hasn't caught up to what we've offered, the queue is full.
    // The available ring is a ring buffer of size `max`; we can push another
    // entry if (avail_idx - used_idx) < max.
    let pending = avail_idx.wrapping_sub(used_idx) as usize;
    if pending >= max {
        return false;
    }

    // Write the head index into the available ring at the current windex.
    grant[ring_entry_offset..ring_entry_offset + 2]
        .copy_from_slice(&(head_index as u16).to_le_bytes());

    // Increment the available idx.
    let new_idx = avail_idx.wrapping_add(1);
    grant[avail_offset + 2..avail_offset + 4].copy_from_slice(&new_idx.to_le_bytes());

    true
}

/// Read a completion from the used ring.
///
/// After the device processes a descriptor, it writes an entry to the used
/// ring and increments the used ring's `idx`. The driver compares the used
/// ring's `idx` against the available ring's `idx` to determine whether a
/// new completion is available.
///
/// Returns `Some((id, bytes_used))` if a completion is available, or `None`
/// if `used.idx == avail.idx` (no new completions).
///
/// Used ring layout (virtio 1.0, struct vring_used):
///   offset 0: `flags` (u16)
///   offset 2: `idx` (u16) — device increments when it completes a chain
///   offset 4: `ring[0].id` (u32)
///   offset 8: `ring[0].len` (u32)
///
/// Available ring layout (struct vring_avail):
///   offset 0: `flags` (u16)
///   offset 2: `idx` (u16) — driver increments when pushing a chain
///   offset 4: `ring[0]` (u16)
pub(crate) fn poll_console_completion(
    grant: &crate::arch::x86_64::virtio::virtqueue_grant,
) -> Option<(usize, u32)> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if max == 0 {
        return None;
    }

    let desc_table_size = max * vring_desc_size;
    let avail_size = (3 * vring_avail_elem_size) + (max * vring_avail_elem_size);
    let avail_offset = (desc_table_size + 4095) & !4095;
    let used_offset = (avail_offset + avail_size + 4095) & !4095;

    if avail_offset + 4 > grant.total_length() || used_offset + 4 > grant.total_length() {
        return None;
    }

    let avail_idx = u16::from_le_bytes([grant[avail_offset + 2], grant[avail_offset + 3]]);
    let used_idx = u16::from_le_bytes([grant[used_offset + 2], grant[used_offset + 3]]);

    if used_idx == avail_idx {
        return None;
    }

    // The device completes chains in order; the newest completion is at
    // (used_idx - 1) % max.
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

/// A virtio-console device handle, ready for console I/O.
///
/// The driver holds two virtqueue grants (RX and TX) and the device's mapped
/// common configuration. It programs the queue descriptor/available/used
/// addresses into the device's common config registers and enables each queue.
///
/// RX queue (queue 0) is used for receiving data from the host; the device
/// writes into driver-provided buffers. TX queue (queue 1) is used for
/// transmitting data to the host; the driver writes into device-readable
/// buffers.
pub(crate) struct virtio_console_driver {
    /// The device's mapped common configuration (for queue programming and
    /// notification).
    config: virtio_mapped_config,
    /// The receive virtqueue grant (host→driver, device-write buffers).
    rx_queue: crate::arch::x86_64::virtio::virtqueue_grant,
    /// The transmit virtqueue grant (driver→host, device-read buffers).
    tx_queue: crate::arch::x86_64::virtio::virtqueue_grant,
    /// Number of descriptors in each virtqueue (they share the same allocation).
    descriptor_count: u16,
}

impl virtio_console_driver {
    /// Construct a driver for a virtio-console device.
    ///
    /// The caller provides the virtio device handle (from the transport core)
    /// and the mapped configuration. The driver allocates two virtqueues (RX
    /// and TX), programs their descriptor/available/used addresses into the
    /// device's common config registers, and enables each queue.
    ///
    /// # Parameters
    ///
    /// * `device` — the virtio device handle from the transport core. Must
    ///   be a virtio-console device (device ID 0x1003).
    /// * `mapped` — the device's mapped MMIO configuration, produced by
    ///   `map_virtio_config` in the platform probe.
    pub(crate) fn initialize(
        device: &mut virtio_device,
        mapped: virtio_mapped_config,
    ) -> Result<Self, virtio_error> {
        // Both RX and TX use the same descriptor count.
        let queue_size = mapped.queue_max_descriptors().unwrap_or(128);
        let descriptor_count =
            queue_size.min(u16::try_from(max_descriptors_in_queue(u16::MAX)).unwrap_or(128));

        // Allocate the RX virtqueue (queue 0).
        let rx_queue = device.allocator().allocate(descriptor_count)?;

        // Program RX queue addresses and enable.
        // SAFETY: We have exclusive access to the device's register block and
        // the RX queue grant is fully initialized. The physical addresses we
        // write point to DMA-allocated memory covered by the grant.
        unsafe {
            mapped.select_queue(virtio_console_rx_queue);
            mapped.set_queue_addresses(
                rx_queue.descriptor_base(),
                rx_queue.available_base(),
                rx_queue.used_base(),
            );
            mapped.enable_queue();
        }

        // Allocate the TX virtqueue (queue 1).
        let tx_queue = device.allocator().allocate(descriptor_count)?;

        // Program TX queue addresses and enable.
        // SAFETY: Same as RX — exclusive access and the grant is initialized.
        unsafe {
            mapped.select_queue(virtio_console_tx_queue);
            mapped.set_queue_addresses(
                tx_queue.descriptor_base(),
                tx_queue.available_base(),
                tx_queue.used_base(),
            );
            mapped.enable_queue();
        }

        Ok(Self {
            config: mapped,
            rx_queue,
            tx_queue,
            descriptor_count,
        })
    }

    /// Send data to the host console (transmit).
    ///
    /// Encodes a single device-read descriptor pointing at `buffer_physical`
    /// with `length` bytes, adds it to the TX queue's available ring, notifies
    /// the device, and polls for completion.
    ///
    /// Returns `Some(bytes_sent)` if the device consumed the buffer, or `None`
    /// if the queue is full or no completion is available.
    ///
    /// The caller provides the physical address of a DMA buffer containing the
    /// data to send. The buffer contents must be written before calling this
    /// method; the driver does not copy data — it only sets up the descriptor.
    pub(crate) fn send(&mut self, buffer_physical: u64, length: u32) -> Option<u32> {
        // Encode a device-read descriptor (no write flag) for the TX queue.
        let head = encode_console_request(&mut self.tx_queue, 0, buffer_physical, length, false)?;

        // Push the chain to the available ring.
        if !push_to_available_ring(&mut self.tx_queue, head, 0) {
            return None;
        }

        // Notify the device that a buffer is available on the TX queue.
        // SAFETY: The common config is mapped and we have exclusive access.
        unsafe {
            self.config.notify_queue(virtio_console_tx_queue);
        }

        // Spin-wait for the device to consume the buffer.
        for _ in 0..1_000_000u32 {
            if let Some((_id, len)) = poll_console_completion(&self.tx_queue) {
                return Some(len);
            }
        }

        None
    }

    /// Receive data from the host console (receive).
    ///
    /// Encodes a single device-write descriptor pointing at `buffer_physical`
    /// with `length` bytes, adds it to the RX queue's available ring, notifies
    /// the device, and polls for completion.
    ///
    /// Returns `Some(bytes_received)` if the device filled the buffer, or
    /// `None` if the queue is full or no data is available.
    ///
    /// The caller provides the physical address of a DMA buffer the device may
    /// write to. After completion, the buffer contains `bytes_received` bytes
    /// of console data.
    pub(crate) fn receive(&mut self, buffer_physical: u64, length: u32) -> Option<u32> {
        // Encode a device-write descriptor for the RX queue.
        let head = encode_console_request(&mut self.rx_queue, 0, buffer_physical, length, true)?;

        // Push the chain to the available ring.
        if !push_to_available_ring(&mut self.rx_queue, head, 0) {
            return None;
        }

        // Notify the device.
        // SAFETY: The common config is mapped and we have exclusive access.
        unsafe {
            self.config.notify_queue(virtio_console_rx_queue);
        }

        // Spin-wait for the device to fill the buffer.
        for _ in 0..1_000_000u32 {
            if let Some((_id, len)) = poll_console_completion(&self.rx_queue) {
                return Some(len);
            }
        }

        None
    }

    /// The device's mapped common configuration.
    pub(crate) fn config(&self) -> &virtio_mapped_config {
        &self.config
    }

    /// The number of descriptors in each virtqueue.
    pub(crate) fn descriptor_count(&self) -> u16 {
        self.descriptor_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtio_console_device_id_is_0x1003() {
        assert_eq!(virtio_console_device, 0x1003);
    }

    #[test]
    fn virtio_console_queue_indices_are_zero_and_one() {
        assert_eq!(virtio_console_rx_queue, 0);
        assert_eq!(virtio_console_tx_queue, 1);
    }

    #[test]
    fn max_descriptors_in_queue_returns_input() {
        assert_eq!(max_descriptors_in_queue(0), 0);
        assert_eq!(max_descriptors_in_queue(1), 1);
        assert_eq!(max_descriptors_in_queue(128), 128);
        assert_eq!(max_descriptors_in_queue(65535), 65535);
    }

    #[test]
    fn rx_and_tx_queue_indices_are_distinct() {
        assert_ne!(virtio_console_rx_queue, virtio_console_tx_queue);
    }
}
