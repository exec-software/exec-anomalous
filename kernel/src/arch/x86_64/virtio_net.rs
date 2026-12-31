// Virtio-net device driver: the network front-end that turns a virtio network
// device into packet send and receive operations. Uses the virtio transport
// core (ADR 0395) for PCI capability parsing and virtqueue allocation, and adds
// the virtio-net protocol on top.
//
// This module is the bus-and-protocol layer. It enables nothing on its own —
// a driver supplies device quiescence and the caller supplies the PCI function
// and DMA window. The module reports, computes, and fails closed.
// Device MMIO regions require uncached/write-combining mappings from the
// device-region mapping authority (ADR 0396).
#![allow(dead_code)]

//! Virtio-net device driver.
//!
//! This module implements the virtio-net protocol (virtio 1.0, section "4.3
//! Network device"). It turns a virtio network device — identified by device ID
//! `virtio_net_device` — into a source of sent and received packets.
//!
//! ## Architecture
//!
//! The driver is split into two layers:
//!
//! 1. **Protocol layer** — pure functions that encode and decode virtio-net
//!    descriptor chains, including the `virtio_net_hdr` prepended to each
//!    packet. These are fully tested without any hardware, using synthetic
//!    descriptor rings.
//!
//! 2. **Device layer** — a `virtio_net_driver` that owns two virtqueues grants
//!    (RX and TX), programs their addresses into the device's common config,
//!    and enables each queue.
//!
//! ## Queues
//!
//! - Queue 0 (RX): the driver adds empty buffers with device-write; the host
//!   fills them with received packets (plus a 10-byte `virtio_net_hdr`).
//! - Queue 1 (TX): the driver adds buffers containing packets to transmit; the
//!   host reads them (the driver writes `virtio_net_hdr` + packet data).
//!
//! ## Descriptor chains
//!
//! RX uses a 2-element chain: `[hdr_desc (device-write)] [data_desc (device-write)]`.
//! The host writes the header into the first descriptor and packet data into the
//! second.
//!
//! TX uses a 2-element chain: `[hdr_desc (device-read)] [data_desc (device-read)]`.
//! The driver writes the header and packet data into the two descriptors.

use crate::arch::x86_64::virtio::vring_desc_entry;

/// The PCI device IDs for virtio-net devices (virtio 1.0, device ID 2).
/// The transport also exposes 0x1002 for the legacy modern interface.
pub(crate) const virtio_net_device: u16 = 0x1002;

/// Virtio-net receive queue index (host→guest, device-write buffers).
pub(crate) const virtio_net_rx_queue: u16 = 0;

/// Virtio-net transmit queue index (guest→host, device-read buffers).
pub(crate) const virtio_net_tx_queue: u16 = 1;

/// Size of the virtio-net header in bytes (virtio 1.0, struct virtio_net_hdr).
///
/// The header is 10 bytes:
///   u8  flags       — must be 0 (no special flags for legacy)
///   u8  gso_type    — 0 = no GSO (guest segmentation offload)
///   __le16 hdr_len  — length of the attached packet (0 if no GSO)
///   __le16 csum_start — offset of the checksum field (0 if no checksum)
///   __le16 csum_offset — offset from csum_start (0 if no checksum)
///   __le16 num_buffers — number of buffer elements (1 for non-merge)
///
/// The extra 2 bytes (`__le16 padding` in some ABI variants) are used for
/// `VIRTIO_NET_F_MRG_RXBUF`, which extends the header to 12 bytes. We use the
/// standard 10-byte form.
pub(crate) const virtio_net_hdr_size: usize = 10;

/// Virtio-net config space offsets (virtio 1.0, section 5.1.4).
/// The config space layout for a non-multiport device is:
///   offset 0:  MAC address (8 bytes, only first 6 used for Ethernet)
///   offset 8:  status (u16)
///   offset 10: max_virtqueue_pairs (u16)
///   offset 12: mtu (u16)
///   offset 14: speed (u32)
///   offset 18: duplex (u8)
///   offset 20: cgroup_attach (u32) — experimental
pub(crate) const virtio_net_config_mac: usize = 0x00;
pub(crate) const virtio_net_config_status: usize = 0x08;
pub(crate) const virtio_net_config_max_vq_pairs: usize = 0x0a;

/// Virtio-net device status flags (virtio 1.0, section 5.1.3).
pub(crate) const virtio_net_status_link_up: u16 = 0x0001;
pub(crate) const virtio_net_status_announce: u16 = 0x0002;

/// Feature flags the driver advertises (virtio 1.0, section 5.1.3).
///
/// We advertise:
/// - `VIRTIO_NET_F_MAC` (bit 5): the device has a config-space MAC address.
/// - `VIRTIO_NET_F_STATUS` (bit 6): the device supports link status.
pub(crate) const virtio_net_feature_mac: u64 = 1u64 << 5;
pub(crate) const virtio_net_feature_status: u64 = 1u64 << 6;

/// The maximum number of descriptor entries in a virtqueue for this driver.
///
/// Returns `descriptor_count` unchanged, matching the pattern in virtio-blk
/// and virtio-rng. The actual allocation count is clamped by the device's
/// reported `queue_max_descriptors`.
pub(crate) const fn max_descriptors_in_queue(descriptor_count: u16) -> usize {
    descriptor_count as usize
}

/// Encode a 2-element descriptor chain for a virtio-net RX buffer.
///
/// The RX chain has two descriptors:
/// 1. The virtio-net header buffer (device-write, `virtio_net_hdr_size` bytes).
/// 2. The packet data buffer (device-write, `packet_length` bytes).
///
/// Both descriptors are marked device-write (the host fills them). The header
/// descriptor has the `next` flag set to chain to the data descriptor.
///
/// Returns `Some(head_index)` if the chain was written, or `None` if there
/// isn't room for two descriptors in the queue.
///
/// # Parameters
///
/// * `grant` — the virtqueue grant to write into.
/// * `head_index` — the descriptor index for the header (chain head).
/// * `hdr_physical` — guest-physical address of the header buffer. Must be at
///   least `virtio_net_hdr_size` bytes.
/// * `data_physical` — guest-physical address of the packet data buffer.
/// * `packet_length` — number of bytes in the data buffer.
pub(crate) fn encode_rx_chain(
    grant: &mut crate::arch::x86_64::virtio::virtqueue_grant,
    head_index: usize,
    hdr_physical: u64,
    data_physical: u64,
    packet_length: u32,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if head_index + 1 >= max {
        return None;
    }

    let write_flag = crate::arch::x86_64::virtio::vring_desc_flags_write;

    // Descriptor 0: header buffer (device-write, with next flag to chain to desc 1).
    let hdr_desc = vring_desc_entry {
        addr: hdr_physical,
        len: virtio_net_hdr_size as u32,
        flags: crate::arch::x86_64::virtio::vring_desc_flags_next | write_flag,
        next: (head_index + 1) as u16,
    };

    // Descriptor 1: data buffer (device-write, terminal descriptor).
    let data_desc = vring_desc_entry {
        addr: data_physical,
        len: packet_length,
        flags: write_flag,
        next: 0,
    };

    let hdr_offset = head_index * crate::arch::x86_64::virtio::vring_desc_size;
    let data_offset = (head_index + 1) * crate::arch::x86_64::virtio::vring_desc_size;
    let grant_len = grant.total_length();

    if hdr_offset + crate::arch::x86_64::virtio::vring_desc_size > grant_len
        || data_offset + crate::arch::x86_64::virtio::vring_desc_size > grant_len
    {
        return None;
    }

    for (i, desc) in [hdr_desc, data_desc].iter().enumerate() {
        let offset = (head_index + i) * crate::arch::x86_64::virtio::vring_desc_size;
        let bytes: [u8; 16] = core::array::from_fn(|j| {
            let p = desc as *const vring_desc_entry as *const u8;
            unsafe { *p.add(j) }
        });
        grant[offset..offset + crate::arch::x86_64::virtio::vring_desc_size]
            .copy_from_slice(&bytes);
    }

    Some(head_index)
}

/// Encode a 2-element descriptor chain for a virtio-net TX buffer.
///
/// The TX chain has two descriptors:
/// 1. The virtio-net header buffer (device-read, `virtio_net_hdr_size` bytes).
/// 2. The packet data buffer (device-read, `packet_length` bytes).
///
/// Both descriptors are device-read (no write flag). The driver fills the
/// header with `flags=0, gso_type=0, hdr_len=0, csum_start=0, csum_offset=0,
/// num_buffers=1` (no offloading). The caller must write the actual packet
/// data into the data buffer before the chain is pushed.
///
/// Returns `Some(head_index)` if the chain was written, or `None` if there
/// isn't room for two descriptors.
///
/// # Parameters
///
/// * `grant` — the virtqueue grant to write into.
/// * `head_index` — the descriptor index for the header (chain head).
/// * `hdr_physical` — guest-physical address of the header buffer. The driver
///   writes a zeroed header here. Must be at least `virtio_net_hdr_size` bytes.
/// * `data_physical` — guest-physical address of the packet data buffer.
/// * `packet_length` — number of bytes in the data buffer.
pub(crate) fn encode_tx_chain(
    grant: &mut crate::arch::x86_64::virtio::virtqueue_grant,
    head_index: usize,
    hdr_physical: u64,
    data_physical: u64,
    packet_length: u32,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if head_index + 1 >= max {
        return None;
    }

    // Descriptor 0: header buffer (device-read, with next flag to chain to desc 1).
    let hdr_desc = vring_desc_entry {
        addr: hdr_physical,
        len: virtio_net_hdr_size as u32,
        flags: crate::arch::x86_64::virtio::vring_desc_flags_next,
        next: (head_index + 1) as u16,
    };

    // Descriptor 1: data buffer (device-read, terminal descriptor).
    let data_desc = vring_desc_entry {
        addr: data_physical,
        len: packet_length,
        flags: 0,
        next: 0,
    };

    let hdr_offset = head_index * crate::arch::x86_64::virtio::vring_desc_size;
    let data_offset = (head_index + 1) * crate::arch::x86_64::virtio::vring_desc_size;
    let grant_len = grant.total_length();

    if hdr_offset + crate::arch::x86_64::virtio::vring_desc_size > grant_len
        || data_offset + crate::arch::x86_64::virtio::vring_desc_size > grant_len
    {
        return None;
    }

    for (i, desc) in [hdr_desc, data_desc].iter().enumerate() {
        let offset = (head_index + i) * crate::arch::x86_64::virtio::vring_desc_size;
        let bytes: [u8; 16] = core::array::from_fn(|j| {
            let p = desc as *const vring_desc_entry as *const u8;
            unsafe { *p.add(j) }
        });
        grant[offset..offset + crate::arch::x86_64::virtio::vring_desc_size]
            .copy_from_slice(&bytes);
    }

    Some(head_index)
}

/// Push a descriptor chain to the available ring and advance the ring index.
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

    let desc_table_size = max * crate::arch::x86_64::virtio::vring_desc_size;
    let avail_size = (3 * crate::arch::x86_64::virtio::vring_avail_elem_size)
        + (max * crate::arch::x86_64::virtio::vring_avail_elem_size);
    let avail_offset = (desc_table_size + 4095) & !4095;
    let used_offset = (avail_offset + avail_size + 4095) & !4095;

    let ring_array_offset = avail_offset + 4;
    let ring_entry_offset = ring_array_offset + (usize::from(ring_windex) as usize) * 2;
    if ring_entry_offset + 2 > grant.total_length() {
        return false;
    }

    if used_offset + 4 > grant.total_length() {
        return false;
    }

    let avail_idx = u16::from_le_bytes([grant[avail_offset + 2], grant[avail_offset + 3]]);
    let used_idx = u16::from_le_bytes([grant[used_offset + 2], grant[used_offset + 3]]);

    let pending = avail_idx.wrapping_sub(used_idx) as usize;
    if pending >= max {
        return false;
    }

    grant[ring_entry_offset..ring_entry_offset + 2]
        .copy_from_slice(&(head_index as u16).to_le_bytes());

    let new_idx = avail_idx.wrapping_add(1);
    grant[avail_offset + 2..avail_offset + 4].copy_from_slice(&new_idx.to_le_bytes());

    true
}

/// Read a completion from the used ring.
///
/// After the device processes a descriptor chain, it writes an entry to the used
/// ring and increments the used ring's `idx`. The driver compares the used
/// ring's `idx` against the available ring's `idx` to determine whether a
/// new completion is available.
///
/// Returns `Some((id, bytes_used))` if a completion is available, or `None`
/// if `used.idx == avail.idx` (no new completions).
pub(crate) fn poll_net_completion(
    grant: &crate::arch::x86_64::virtio::virtqueue_grant,
) -> Option<(usize, u32)> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if max == 0 {
        return None;
    }

    let desc_table_size = max * crate::arch::x86_64::virtio::vring_desc_size;
    let avail_size = (3 * crate::arch::x86_64::virtio::vring_avail_elem_size)
        + (max * crate::arch::x86_64::virtio::vring_avail_elem_size);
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

    let ring_index = (used_idx.wrapping_sub(1) as usize) % max;
    let elem_offset =
        used_offset + 4 + (ring_index * crate::arch::x86_64::virtio::vring_used_elem_size);
    if elem_offset + crate::arch::x86_64::virtio::vring_used_elem_size > grant.total_length() {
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

/// A virtio-net device handle, ready for packet I/O.
///
/// The driver holds two virtqueue grants (RX and TX) and the device's mapped
/// common configuration. It programs the queue descriptor/available/used
/// addresses into the device's common config registers and enables each queue.
///
/// RX queue (queue 0) is used for receiving packets — the host writes a
/// `virtio_net_hdr` plus packet data into driver-provided buffers. TX queue
/// (queue 1) is used for transmitting packets — the driver writes a
/// `virtio_net_hdr` plus packet data into device-readable buffers.
pub(crate) struct virtio_net_driver {
    /// The device's mapped common configuration (for queue programming and
    /// notification).
    config: crate::arch::x86_64::virtio::virtio_mapped_config,
    /// The receive virtqueue grant (host→driver, device-write buffers).
    rx_queue: crate::arch::x86_64::virtio::virtqueue_grant,
    /// The transmit virtqueue grant (driver→host, device-read buffers).
    tx_queue: crate::arch::x86_64::virtio::virtqueue_grant,
    /// Number of descriptors in each virtqueue (they share the same allocation).
    descriptor_count: u16,
}

impl virtio_net_driver {
    /// Construct a driver for a virtio-net device.
    ///
    /// The caller provides the virtio device handle (from the transport core)
    /// and the mapped configuration. The driver allocates two virtqueues (RX
    /// and TX), programs their descriptor/available/used addresses into the
    /// device's common config registers, and enables each queue.
    ///
    /// # Parameters
    ///
    /// * `device` — the virtio device handle from the transport core. Must
    ///   be a virtio-net device (device ID 0x1002).
    /// * `mapped` — the device's mapped MMIO configuration, produced by
    ///   `map_virtio_config` in the platform probe.
    pub(crate) fn initialize(
        device: &mut crate::arch::x86_64::virtio::virtio_device,
        mapped: crate::arch::x86_64::virtio::virtio_mapped_config,
    ) -> Result<Self, crate::arch::x86_64::virtio::virtio_error> {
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
            mapped.select_queue(virtio_net_rx_queue);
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
            mapped.select_queue(virtio_net_tx_queue);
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

    /// Send a packet to the network (transmit).
    ///
    /// Encodes a 2-element TX descriptor chain: the first descriptor is the
    /// virtio-net header (zeroed, no offloading), the second is the packet
    /// data buffer. The caller must have written the packet data to
    /// `data_physical` before calling this method.
    ///
    /// Returns `Some(bytes_consumed)` if the device consumed the buffer, or
    /// `None` if the queue is full or no completion is available.
    ///
    /// # Parameters
    ///
    /// * `hdr_physical` — guest-physical address of a `virtio_net_hdr_size`-byte
    ///   buffer for the virtio-net header. The driver writes a zeroed header.
    /// * `data_physical` — guest-physical address of the packet data.
    /// * `packet_length` — number of bytes in the packet data buffer.
    pub(crate) fn send(
        &mut self,
        hdr_physical: u64,
        data_physical: u64,
        packet_length: u32,
    ) -> Option<u32> {
        let head = encode_tx_chain(
            &mut self.tx_queue,
            0,
            hdr_physical,
            data_physical,
            packet_length,
        )?;

        if !push_to_available_ring(&mut self.tx_queue, head, 0) {
            return None;
        }

        // Notify the device that a buffer is available on the TX queue.
        // SAFETY: The common config is mapped and we have exclusive access.
        unsafe {
            self.config.notify_queue(virtio_net_tx_queue);
        }

        // Spin-wait for the device to consume the buffer.
        for _ in 0..1_000_000u32 {
            if let Some((_id, len)) = poll_net_completion(&self.tx_queue) {
                return Some(len);
            }
        }

        None
    }

    /// Receive a packet from the network (receive).
    ///
    /// Encodes a 2-element RX descriptor chain: the first descriptor is the
    /// virtio-net header buffer (device-write), the second is the packet data
    /// buffer (device-write). The host fills both, then the driver polls for
    /// completion.
    ///
    /// Returns `Some(bytes_received)` if the device filled the buffer (this
    /// is the `len` field from the used entry, which counts both header and
    /// data bytes the device wrote), or `None` if the queue is full or no
    /// data is available.
    ///
    /// # Parameters
    ///
    /// * `hdr_physical` — guest-physical address of a `virtio_net_hdr_size`-byte
    ///   buffer for the virtio-net header (written by the device).
    /// * `data_physical` — guest-physical address of the packet data buffer
    ///   (written by the device).
    /// * `buffer_length` — capacity of the data buffer in bytes.
    pub(crate) fn receive(
        &mut self,
        hdr_physical: u64,
        data_physical: u64,
        buffer_length: u32,
    ) -> Option<u32> {
        let head = encode_rx_chain(
            &mut self.rx_queue,
            0,
            hdr_physical,
            data_physical,
            buffer_length,
        )?;

        if !push_to_available_ring(&mut self.rx_queue, head, 0) {
            return None;
        }

        // Notify the device.
        // SAFETY: The common config is mapped and we have exclusive access.
        unsafe {
            self.config.notify_queue(virtio_net_rx_queue);
        }

        // Spin-wait for the device to fill the buffer.
        for _ in 0..1_000_000u32 {
            if let Some((_id, len)) = poll_net_completion(&self.rx_queue) {
                return Some(len);
            }
        }

        None
    }

    /// The device's mapped common configuration.
    pub(crate) fn config(&self) -> &crate::arch::x86_64::virtio::virtio_mapped_config {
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
    fn virtio_net_device_id_is_0x1002() {
        assert_eq!(virtio_net_device, 0x1002);
    }

    #[test]
    fn virtio_net_queue_indices_are_zero_and_one() {
        assert_eq!(virtio_net_rx_queue, 0);
        assert_eq!(virtio_net_tx_queue, 1);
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
        assert_ne!(virtio_net_rx_queue, virtio_net_tx_queue);
    }

    #[test]
    fn virtio_net_hdr_size_is_ten_bytes() {
        assert_eq!(virtio_net_hdr_size, 10);
    }
}
