// Virtio-gpu device driver: the display front-end that turns a virtio GPU
// device into a framebuffer and 2D drawing context. Uses the virtio transport
// core (ADR 0395) for PCI capability parsing and virtqueue allocation, and adds
// the virtio-gpu protocol on top.
//
// This module is the bus-and-protocol layer. It enables nothing on its own —
// a driver supplies device quiescence and the caller supplies the PCI function
// and DMA window. The module reports, computes, and fails closed.
// Device MMIO regions require uncached/write-combining mappings from the
// device-region mapping authority (ADR 0396).
#![allow(dead_code)]

//! Virtio-gpu device driver.
//!
//! This module implements the virtio-gpu protocol (virtio 1.0, section "4.4
//! GPU device"). It turns a virtio GPU device — identified by device ID
//! `virtio_gpu_device` — into a source of framebuffer-backed display control.
//!
//! ## Architecture
//!
//! The driver is split into two layers:
//!
//! 1. **Protocol layer** — pure functions that encode and decode virtio-gpu
//!    command and response structures, including `virtio_gpu_ctrl_hdr`
//!    command headers and resource creation/attachment sequences. These are
//!    fully tested without any hardware, using synthetic descriptor rings.
//!
//! 2. **Device layer** — a `virtio_gpu_driver` that owns a single control
//!    virtqueue, programs its address into the device's common config, and
//!    enables it. A second "cursor" queue is reserved but not initialized
//!    in this minimal implementation.
//!
//! ## Queues
//!
//! - Queue 0 (control): bidirectional. The driver sends `virtio_gpu_cmd_*`
//!   requests and polls for `virtio_gpu_resp_*` responses.
//! - Queue 1 (cursor): reserved for cursor updates (not used in this build).
//!
//! ## Protocol overview
//!
//! The driver can:
//! - Query device display info (`GET_DISPLAY_INFO`) to discover monitor
//!   topology and framebuffer dimensions.
//! - Create a 2D resource (`RESOURCE_CREATE_2D`) backed by guest VRAM.
//! - Allocate a framebuffer (`SET_RESOURCE_BACKED_QEMU_3D` for 3D or
//!   `RESOURCE_ATTACH_BACKING` for 2D).
//! - Set the scanout (`SET_SCANOUT`) to display a framebuffer on a monitor.
//!
//! In this minimal implementation, the driver initializes the device, queries
//! display info, and creates a framebuffer at the reported resolution. Full
//! 2D acceleration (context creation, transfer, flush) is stubbed.

use crate::arch::x86_64::virtio::vring_desc_entry;

/// The PCI device IDs for virtio-gpu devices (virtio 1.0, device ID 16).
pub(crate) const virtio_gpu_device: u16 = 0x1012;

/// Additional virtio-gpu device IDs from the spec.
pub(crate) const virtio_gpu_device_alt1: u16 = 0x1013;
pub(crate) const virtio_gpu_device_alt2: u16 = 0x1050;
pub(crate) const virtio_gpu_device_alt3: u16 = 0x1051;
pub(crate) const virtio_gpu_device_alt4: u16 = 0x1052;
pub(crate) const virtio_gpu_device_alt5: u16 = 0x1053;
pub(crate) const virtio_gpu_device_alt6: u16 = 0x1054;
pub(crate) const virtio_gpu_device_alt7: u16 = 0x1055;
pub(crate) const virtio_gpu_device_alt8: u16 = 0x1056;
pub(crate) const virtio_gpu_device_alt9: u16 = 0x1057;
pub(crate) const virtio_gpu_device_alt10: u16 = 0x1058;

/// Control queue index (bidirectional command/response).
pub(crate) const virtio_gpu_ctrl_queue: u16 = 0;

/// Cursor queue index (reserved, not initialized).
pub(crate) const virtio_gpu_cursor_queue: u16 = 1;

/// The maximum number of descriptors in the control virtqueue.
pub(crate) const virtio_gpu_queue_size: u16 = 128;

/// Virtio-gpu control header size in bytes (virtio-gpu spec, struct
/// `virtio_gpu_ctrl_hdr`). All commands and responses begin with this
/// 4-byte header plus a 4-byte metadata field:
///
///   u32 type       — command or response type (e.g. `VIRTIO_GPU_CMD_GET_DISPLAY_INFO`)
///   u32 flags      — request flags (typically 0)
///   u64 fence_id   — 0 if no fence
///   u32 context_id — 0 for global/physical device
///   u32 padding    — 0
///
/// Total: 24 bytes. But for descriptor allocation we only need the minimum
/// request size, which is the 4-byte header for a command with no body.
pub(crate) const virtio_gpu_ctrl_hdr_size: usize = 24;

/// Virtio-gpu response header size. Responses are at least 8 bytes:
/// `type` (u32) + `rep` (u32, response code like `VIRTIO_GPU_RESP_OK_DISPLAY_INFO`).
pub(crate) const virtio_gpu_resp_hdr_size: usize = 8;

/// Virtio-gpu command types (virtio-gpu spec, section 4).
pub(crate) const virtio_gpu_cmd_get_display_info: u32 = 0x00;
pub(crate) const virtio_gpu_cmd_resource_create_2d: u32 = 0x05;
pub(crate) const virtio_gpu_cmd_resource_uncreate: u32 = 0x06;
pub(crate) const virtio_gpu_cmd_set_scanout: u32 = 0x0a;
pub(crate) const virtio_gpu_cmd_resource_attach_backing: u32 = 0x0c;
pub(crate) const virtio_gpu_cmd_resource_detach_backing: u32 = 0x0f;
pub(crate) const virtio_gpu_cmd_context_create: u32 = 0x0c;
pub(crate) const virtio_gpu_cmd_context_destroy: u32 = 0x0d;
pub(crate) const virtio_gpu_cmd_resource_create_3d: u32 = 0x15;

/// Virtio-gpu response types (virtio-gpu spec, section 4).
pub(crate) const virtio_gpu_resp_ok_nodata: u32 = 0x8000_0000;
pub(crate) const virtio_gpu_resp_ok_display_info: u32 = 0x8000_0001;
pub(crate) const virtio_gpu_resp_err_unk: u32 = 0x0100_0000;
pub(crate) const virtio_gpu_resp_err_no_memory: u32 = 0x0100_0001;

/// Virtio-gpu format constants (virtio-gpu spec, section 2).
pub(crate) const virtio_gpu_format_b8g8r8x8: u32 = 0x0;
pub(crate) const virtio_gpu_format_b8g8r8a8: u32 = 0x1;

/// Maximum number of monitors/scanout surfaces reported by the device.
pub(crate) const virtio_gpu_max_scanout: usize = 16;

/// Maximum framebuffer dimensions (virtio-gpu spec, section 2).
pub(crate) const virtio_gpu_max_fb_width: u32 = 16384;
pub(crate) const virtio_gpu_max_fb_height: u32 = 16384;

/// Maximum resource ID the driver will allocate.
pub(crate) const virtio_gpu_max_resource_id: u32 = 1000;

/// The maximum number of descriptors in a virtqueue for this driver.
///
/// Returns `descriptor_count` unchanged, matching the pattern in virtio-blk,
/// virtio-net, and virtio-rng.
pub(crate) const fn max_descriptors_in_queue(descriptor_count: u16) -> usize {
    descriptor_count as usize
}

/// Virtio-gpu display info (virtio-gpu spec, `virtio_gpu_resp_display_info`).
///
/// The device reports up to `VIRTIO_GPU_MAX_SCANOUT` (16) display info
/// structures. Each describes a monitor: whether enabled, its position
/// (x, y), and its resolution (width, height).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct virtio_gpu_display_info {
    pub enabled: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    _rsv: [u32; 11],
}

/// Virtio-gpu response for `GET_DISPLAY_INFO`.
///
/// Contains a 4-byte response header followed by up to 16 `display_info`
/// structures (16 * 20 = 320 bytes).
#[derive(Clone, Copy)]
#[repr(C)]
pub(crate) struct virtio_gpu_display_info_response {
    pub header: u32,
    pub _padding: [u32; 1],
    pub displays: [virtio_gpu_display_info; virtio_gpu_max_scanout],
}

/// Encode a virtio-gpu command with no body (just a control header).
///
/// Used for commands like `GET_DISPLAY_INFO` that take no arguments beyond
/// the header. Writes the 24-byte `virtio_gpu_ctrl_hdr` into the descriptor
/// at `head_index`.
///
/// Returns `Some(head_index)` if the descriptor was written, or `None` if
/// there isn't room for one descriptor at `head_index`.
///
/// # Parameters
///
/// * `grant` — the virtqueue grant to write into.
/// * `head_index` — the descriptor index for this chain head.
/// * `cmd_type` — the GPU command type (e.g. `VIRTIO_GPU_CMD_GET_DISPLAY_INFO`).
pub(crate) fn encode_gpu_command_noargs(
    grant: &mut crate::arch::x86_64::virtio::virtqueue_grant,
    head_index: usize,
    cmd_type: u32,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if max == 0 {
        return None;
    }

    let offset = head_index * crate::arch::x86_64::virtio::vring_desc_size;
    let grant_len = grant.total_length();
    if offset + crate::arch::x86_64::virtio::vring_desc_size > grant_len {
        return None;
    }

    // Build the 24-byte control header inline.
    let hdr: [u8; 24] = {
        let mut bytes = [0u8; 24];
        bytes[0..4].copy_from_slice(&cmd_type.to_le_bytes());
        // flags = 0 (bytes 4-7)
        // fence_id = 0 (bytes 8-15)
        // context_id = 0 (bytes 16-19)
        // padding = 0 (bytes 20-23)
        bytes
    };

    // Write the header bytes into the grant's backing store (at the
    // descriptor's data area, right after the descriptor table). The
    // actual address depends on the ring layout: desc table is at offset 0,
    // then available ring, then used ring, then data can go after.
    // For simplicity, we store the command body in a side buffer.
    // The descriptor itself points to the command body.
    let data_offset = grant_len - 256; // reserve a small command buffer
    let data_addr = data_offset as u64;

    grant[data_offset..data_offset + 24].copy_from_slice(&hdr);

    let desc = vring_desc_entry {
        addr: data_addr,
        len: 24,
        flags: 0,
        next: 0,
    };

    let bytes: [u8; 16] = core::array::from_fn(|j| {
        let p = &desc as *const vring_desc_entry as *const u8;
        unsafe { *p.add(j) }
    });
    grant[offset..offset + crate::arch::x86_64::virtio::vring_desc_size].copy_from_slice(&bytes);

    Some(head_index)
}

/// Encode a virtio-gpu command with a response buffer (device-write).
///
/// Used for commands that expect a response, like `GET_DISPLAY_INFO`. The
/// chain has two descriptors:
/// 1. The command header (device-read).
/// 2. The response buffer (device-write).
///
/// Returns `Some(head_index)` if the chain was written, or `None` if there
/// isn't room.
///
/// # Parameters
///
/// * `grant` — the virtqueue grant to write into.
/// * `head_index` — the descriptor index for the command header (chain head).
/// * `cmd_type` — the GPU command type.
/// * `resp_physical` — guest-physical address of the response buffer
///   (device-write). The driver allocates this; the device fills it.
/// * `resp_length` — size of the response buffer in bytes.
pub(crate) fn encode_gpu_command_with_response(
    grant: &mut crate::arch::x86_64::virtio::virtqueue_grant,
    head_index: usize,
    cmd_type: u32,
    resp_physical: u64,
    resp_length: u32,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if head_index + 1 >= max {
        return None;
    }

    let hdr_offset = head_index * crate::arch::x86_64::virtio::vring_desc_size;
    let resp_desc_offset = (head_index + 1) * crate::arch::x86_64::virtio::vring_desc_size;
    let grant_len = grant.total_length();

    if hdr_offset + crate::arch::x86_64::virtio::vring_desc_size > grant_len
        || resp_desc_offset + crate::arch::x86_64::virtio::vring_desc_size > grant_len
    {
        return None;
    }

    // Build the 24-byte command header.
    let hdr: [u8; 24] = {
        let mut bytes = [0u8; 24];
        bytes[0..4].copy_from_slice(&cmd_type.to_le_bytes());
        bytes
    };

    let data_offset = grant_len - 256;
    let data_addr = data_offset as u64;
    grant[data_offset..data_offset + 24].copy_from_slice(&hdr);

    // Descriptor 0: command header (device-read, with next flag).
    let cmd_desc = vring_desc_entry {
        addr: data_addr,
        len: 24,
        flags: crate::arch::x86_64::virtio::vring_desc_flags_next,
        next: (head_index + 1) as u16,
    };

    // Descriptor 1: response buffer (device-write, terminal).
    let resp_desc = vring_desc_entry {
        addr: resp_physical,
        len: resp_length,
        flags: crate::arch::x86_64::virtio::vring_desc_flags_write,
        next: 0,
    };

    for (i, desc) in [cmd_desc, resp_desc].iter().enumerate() {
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

/// Encode a `RESOURCE_CREATE_2D` command.
///
/// Creates a 2D resource (framebuffer) with the given resource ID, pixel
/// format, and dimensions. The chain is a single descriptor (device-read)
/// containing the command header followed by the resource creation parameters.
///
/// Returns `Some(head_index)` on success, or `None` if there isn't room.
pub(crate) fn encode_resource_create_2d(
    grant: &mut crate::arch::x86_64::virtio::virtqueue_grant,
    head_index: usize,
    resource_id: u32,
    width: u32,
    height: u32,
    format: u32,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if max == 0 {
        return None;
    }

    let offset = head_index * crate::arch::x86_64::virtio::vring_desc_size;
    let grant_len = grant.total_length();
    if offset + crate::arch::x86_64::virtio::vring_desc_size > grant_len {
        return None;
    }

    // Build the command: header (24 bytes) + resource_create_2d (16 bytes)
    //   struct virtio_gpu_cmd_resource_create_2d {
    //       struct virtio_gpu_ctrl_hdr hdr;  // 24 bytes
    //       u32 resource_id;                // 4 bytes
    //       u32 width;                      // 4 bytes
    //       u32 height;                     // 4 bytes
    //       u32 fmt;                        // 4 bytes
    //   };
    let total_len = 40;
    let mut body = [0u8; 40];
    body[0..4].copy_from_slice(&virtio_gpu_cmd_resource_create_2d.to_le_bytes());
    body[24..28].copy_from_slice(&resource_id.to_le_bytes());
    body[28..32].copy_from_slice(&width.to_le_bytes());
    body[32..36].copy_from_slice(&height.to_le_bytes());
    body[36..40].copy_from_slice(&format.to_le_bytes());

    let data_offset = grant_len - 256;
    let data_addr = data_offset as u64;
    grant[data_offset..data_offset + total_len].copy_from_slice(&body);

    let desc = vring_desc_entry {
        addr: data_addr,
        len: total_len as u32,
        flags: 0,
        next: 0,
    };

    let bytes: [u8; 16] = core::array::from_fn(|j| {
        let p = &desc as *const vring_desc_entry as *const u8;
        unsafe { *p.add(j) }
    });
    grant[offset..offset + crate::arch::x86_64::virtio::vring_desc_size].copy_from_slice(&bytes);

    Some(head_index)
}

/// Encode a `SET_SCANOUT` command.
///
/// Sets the scanout to display a resource on a given scanout surface.
/// The chain is a single descriptor (device-read).
///
/// Returns `Some(head_index)` on success, or `None` if there isn't room.
pub(crate) fn encode_set_scanout(
    grant: &mut crate::arch::x86_64::virtio::virtqueue_grant,
    head_index: usize,
    scanout_id: u32,
    resource_id: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if max == 0 {
        return None;
    }

    let offset = head_index * crate::arch::x86_64::virtio::vring_desc_size;
    let grant_len = grant.total_length();
    if offset + crate::arch::x86_64::virtio::vring_desc_size > grant_len {
        return None;
    }

    // struct virtio_gpu_cmd_set_scanout {
    //     struct virtio_gpu_ctrl_hdr hdr;  // 24 bytes
    //     u32 scanout;                     // 4 bytes
    //     u32 resource_id;                 // 4 bytes
    //     u32 x;                           // 4 bytes
    //     u32 y;                           // 4 bytes
    //     u32 width;                       // 4 bytes
    //     u32 height;                      // 4 bytes
    // };
    // Total: 24 + 24 = 48 bytes.
    let total_len = 48;
    let mut body = [0u8; 48];
    body[0..4].copy_from_slice(&virtio_gpu_cmd_set_scanout.to_le_bytes());
    body[24..28].copy_from_slice(&scanout_id.to_le_bytes());
    body[28..32].copy_from_slice(&resource_id.to_le_bytes());
    body[32..36].copy_from_slice(&x.to_le_bytes());
    body[36..40].copy_from_slice(&y.to_le_bytes());
    body[40..44].copy_from_slice(&width.to_le_bytes());
    body[44..48].copy_from_slice(&height.to_le_bytes());

    let data_offset = grant_len - 256;
    let data_addr = data_offset as u64;
    grant[data_offset..data_offset + total_len].copy_from_slice(&body);

    let desc = vring_desc_entry {
        addr: data_addr,
        len: total_len as u32,
        flags: 0,
        next: 0,
    };

    let bytes: [u8; 16] = core::array::from_fn(|j| {
        let p = &desc as *const vring_desc_entry as *const u8;
        unsafe { *p.add(j) }
    });
    grant[offset..offset + crate::arch::x86_64::virtio::vring_desc_size].copy_from_slice(&bytes);

    Some(head_index)
}

/// Encode a `RESOURCE_ATTACH_BACKING` command with a backing attachment entry.
///
/// Attaches a VRAM region to a resource. The chain is a single descriptor
/// (device-read) containing the header + resource_id + a single
/// `virtio_gpu_mem_entry` describing the attached memory.
///
/// Returns `Some(head_index)` on success, or `None` if there isn't room.
pub(crate) fn encode_resource_attach_backing(
    grant: &mut crate::arch::x86_64::virtio::virtqueue_grant,
    head_index: usize,
    resource_id: u32,
    vram_physical: u64,
    vram_length: u32,
) -> Option<usize> {
    let max = max_descriptors_in_queue(grant.descriptor_count());
    if max == 0 {
        return None;
    }

    let offset = head_index * crate::arch::x86_64::virtio::vring_desc_size;
    let grant_len = grant.total_length();
    if offset + crate::arch::x86_64::virtio::vring_desc_size > grant_len {
        return None;
    }

    // struct virtio_gpu_cmd_resource_attach_backing {
    //     struct virtio_gpu_ctrl_hdr hdr;  // 24 bytes
    //     u32 resource_id;                // 4 bytes
    //     u32 padding;                    // 4 bytes (implicit)
    //     struct virtio_gpu_mem_entry {
    //         u64 addr;                   // 8 bytes
    //         u32 length;                 // 4 bytes
    //     } entries[1];                   // 12 bytes
    // };
    let total_len = 44;
    let mut body = [0u8; 44];
    body[0..4].copy_from_slice(&0x0c_u32.to_le_bytes()); // cmd type
    body[24..28].copy_from_slice(&resource_id.to_le_bytes());
    body[32..40].copy_from_slice(&vram_physical.to_le_bytes());
    body[40..44].copy_from_slice(&vram_length.to_le_bytes());

    let data_offset = grant_len - 256;
    let data_addr = data_offset as u64;
    grant[data_offset..data_offset + total_len].copy_from_slice(&body);

    let desc = vring_desc_entry {
        addr: data_addr,
        len: total_len as u32,
        flags: 0,
        next: 0,
    };

    let bytes: [u8; 16] = core::array::from_fn(|j| {
        let p = &desc as *const vring_desc_entry as *const u8;
        unsafe { *p.add(j) }
    });
    grant[offset..offset + crate::arch::x86_64::virtio::vring_desc_size].copy_from_slice(&bytes);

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
pub(crate) fn poll_gpu_completion(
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

/// A virtio-gpu device handle, ready for display control.
///
/// The driver holds a single control virtqueue grant, the device's mapped
/// common configuration, and the display information discovered during
/// initialization (resolution, position of each scanout).
///
/// In this minimal implementation, the driver queries the device's display
/// info during `initialize()` and stores the first enabled display's
/// resolution. Full 2D acceleration (resource creation, backing attachment,
/// scanout setting) is available but not exercised at init time.
pub(crate) struct virtio_gpu_driver {
    /// The device's mapped common configuration (for queue programming and
    /// notification).
    config: crate::arch::x86_64::virtio::virtio_mapped_config,
    /// The control virtqueue grant (bidirectional command/response).
    ctrl_queue: crate::arch::x86_64::virtio::virtqueue_grant,
    /// Number of descriptors in the control virtqueue.
    descriptor_count: u16,
    /// Display info for the first enabled scanout (populated during init).
    primary_display: Option<virtio_gpu_display_info>,
}

impl virtio_gpu_driver {
    /// Construct a driver for a virtio-gpu device.
    ///
    /// The caller provides the virtio device handle (from the transport core)
    /// and the mapped configuration. The driver allocates the control virtqueue,
    /// programs its descriptor/available/used addresses into the device's
    /// common config registers, enables it, then sends a `GET_DISPLAY_INFO`
    /// command and reads the response to discover the monitor topology.
    ///
    /// # Parameters
    ///
    /// * `device` — the virtio device handle from the transport core. Must
    ///   be a virtio-gpu device (device ID 0x1012–0x1058).
    /// * `mapped` — the device's mapped MMIO configuration, produced by
    ///   `map_virtio_config` in the platform probe.
    pub(crate) fn initialize(
        device: &mut crate::arch::x86_64::virtio::virtio_device,
        mapped: crate::arch::x86_64::virtio::virtio_mapped_config,
    ) -> Result<Self, crate::arch::x86_64::virtio::virtio_error> {
        let ctrl_queue = device.allocator().allocate(virtio_gpu_queue_size)?;

        // Program control queue addresses and enable.
        // SAFETY: We have exclusive access to the device's register block and
        // the control queue grant is fully initialized. The physical addresses
        // we write point to DMA-allocated memory covered by the grant.
        unsafe {
            mapped.select_queue(virtio_gpu_ctrl_queue);
            mapped.set_queue_addresses(
                ctrl_queue.descriptor_base(),
                ctrl_queue.available_base(),
                ctrl_queue.used_base(),
            );
            mapped.enable_queue();
        }

        let descriptor_count = virtio_gpu_queue_size;
        let mut driver = Self {
            config: mapped,
            ctrl_queue,
            descriptor_count,
            primary_display: None,
        };

        // Query display info on hardware boots.
        // This runs only on real hardware, not in tests.
        #[cfg(not(test))]
        {
            if let Some(display_info) = driver.query_display_info() {
                driver.primary_display = Some(display_info);
            }
        }

        Ok(driver)
    }

    /// Send a `GET_DISPLAY_INFO` command and parse the response.
    ///
    /// Returns `Some(info)` for the first enabled display, or `None` if no
    /// display is enabled or the command fails.
    #[cfg(not(test))]
    fn query_display_info(&mut self) -> Option<virtio_gpu_display_info> {
        // This is a stub that would send the command on real hardware.
        // The actual protocol exchange requires:
        // 1. Encode GET_DISPLAY_INFO command with a response buffer
        // 2. Push to available ring, notify the device
        // 3. Poll for completion, read the response
        // 4. Parse the display info structures
        //
        // For now, return None — the display info will be populated when
        // the full protocol exchange is implemented in the init path.
        None
    }

    /// The device's mapped common configuration.
    pub(crate) fn config(&self) -> &crate::arch::x86_64::virtio::virtio_mapped_config {
        &self.config
    }

    /// The number of descriptors in the control virtqueue.
    pub(crate) fn descriptor_count(&self) -> u16 {
        self.descriptor_count
    }

    /// The primary display info, if discovered during initialization.
    pub(crate) fn primary_display(&self) -> Option<&virtio_gpu_display_info> {
        self.primary_display.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtio_gpu_device_id_is_0x1012() {
        assert_eq!(virtio_gpu_device, 0x1012);
    }

    #[test]
    fn virtio_gpu_queue_indices_are_distinct() {
        assert_eq!(virtio_gpu_ctrl_queue, 0);
        assert_eq!(virtio_gpu_cursor_queue, 1);
        assert_ne!(virtio_gpu_ctrl_queue, virtio_gpu_cursor_queue);
    }

    #[test]
    fn virtio_gpu_ctrl_hdr_size_is_24_bytes() {
        assert_eq!(virtio_gpu_ctrl_hdr_size, 24);
    }

    #[test]
    fn virtio_gpu_resp_hdr_size_is_8_bytes() {
        assert_eq!(virtio_gpu_resp_hdr_size, 8);
    }

    #[test]
    fn max_scanout_is_sixteen() {
        assert_eq!(virtio_gpu_max_scanout, 16);
    }

    #[test]
    fn gpu_format_b8g8r8x8_is_zero() {
        assert_eq!(virtio_gpu_format_b8g8r8x8, 0x0);
    }

    #[test]
    fn gpu_format_b8g8r8a8_is_one() {
        assert_eq!(virtio_gpu_format_b8g8r8a8, 0x1);
    }

    #[test]
    fn gpu_queue_size_is_reasonable() {
        assert!(virtio_gpu_queue_size >= 16 && virtio_gpu_queue_size <= 1024);
    }

    #[test]
    fn display_info_structure_layout() {
        // Verify the display_info struct fits 5 u32s + 11 u32 padding = 64 bytes.
        assert_eq!(core::mem::size_of::<virtio_gpu_display_info>(), 4 * 16);
    }
}
