//! Running the virtio network preparation against real hardware.
//!
//! Everything the preparation decides is settled in modules that take their
//! register access as an argument, so this supplies the one implementation
//! that touches a device and reports what came back. It is the only place in
//! this sequence that performs port I/O.
//!
//! The report is flat and owns no pointer, so the caller can write it out
//! without reaching back into anything described here.

use super::device_memory::device_window;
use super::device_region::{bus_master, configuration_access};
use super::virtio_device::{
    common_configuration, driver_ok, failed, needs_reset, negotiate, ready, version_1, virtio_error,
};
use super::virtio_network::{prepare, prepare_error};
use super::virtio_network_frame::{build, transmit_bytes};
use super::virtio_pci::structure_kind;
use super::virtqueue::layout;
use super::virtqueue_install::{install, install_bytes, install_named};
use super::virtqueue_notify::{notify, notify_named, queue_notify_off};
use super::virtqueue_rings::{buffer, fill, fill_named};
use super::virtqueue_used::{entry, published, used_named};

/// Offsets within a virtio common configuration structure, which the
/// specification fixes.
const device_feature_select: u32 = 0x00;
const device_feature: u32 = 0x04;
const driver_feature_select: u32 = 0x08;
const driver_feature: u32 = 0x0c;
const device_status: u32 = 0x14;
const queue_select: u32 = 0x16;
const queue_size: u32 = 0x18;
/// The bytes the handshake needs. The structure is longer, but everything past
/// this belongs to the queues.
const handshake_bytes: u32 = 0x16;
/// The bytes needed to also select a queue and read its size.
const queue_query_bytes: u32 = 0x1a;

/// The one optional feature asked for, so that reading the upper half of the
/// feature set is proved by something other than bit 32 alone. A device that
/// does not offer it still negotiates; nothing here needs a MAC address.
const network_mac: u64 = 1 << 5;

/// The command register bit that lets a device answer for its memory regions.
/// Without it every read of those registers returns all ones.
const memory_space: u32 = 1 << 1;
const command: u32 = 4;

/// What the probe saw, in a shape that can be written to a log as it stands.
pub struct virtio_network_report {
    /// Whether a function was prepared. When false, `refusal` says why and
    /// every address below is zero.
    pub found: bool,
    /// A stable short reason, empty when a function was prepared.
    pub refusal: &'static str,
    /// Which structure the refusal concerns, empty when it concerns none.
    pub refused_structure: &'static str,
    pub address: u32,
    pub common_base: u64,
    pub common_length: u32,
    pub notify_base: u64,
    pub notify_length: u32,
    pub notify_multiplier: u32,
    /// Whether the probe had to switch memory decoding on. False means the
    /// firmware had already done it.
    pub decode_enabled_here: bool,
    /// Empty when the handshake succeeded, otherwise why it stopped.
    pub handshake_refusal: &'static str,
    /// The feature set both sides agreed, zero when the handshake did not run.
    pub agreed_features: u64,
    /// The device's status once the handshake finished.
    pub status: u8,
    /// Whether the device is bus mastering. The probe never sets this; it is
    /// reported so that the claim can be checked rather than believed.
    pub bus_master_on: bool,
    /// The number of descriptors the device offers on its first queue, zero
    /// when it was not read.
    pub queue_size: u16,
    /// What one queue of that size would occupy, zero when there is no such
    /// layout.
    pub queue_total_length: u32,
    /// Empty when a queue was installed, otherwise why it was not. Set only
    /// once the gate runs; before that nothing has been attempted.
    pub install_refusal: &'static str,
    /// Frames taken for the queue, zero when none were. These are never
    /// released: see the gate below.
    pub queue_frames: u32,
    /// Where the device was told its three structures are, all zero until the
    /// device has confirmed every one of them.
    pub descriptor_address: u64,
    pub available_address: u64,
    pub used_address: u64,
    /// Whether the device confirmed the queue is enabled.
    pub queue_enabled: bool,
    /// Whether this kernel granted bus mastering, as opposed to finding it
    /// already on. Reported separately from `bus_master_on` so the grant can
    /// be attributed rather than assumed.
    pub bus_master_granted: bool,
    /// Empty when receive buffers were offered, otherwise why they were not.
    pub offer_refusal: &'static str,
    /// How many buffers were described and offered, and the frames they take.
    pub buffers_offered: u16,
    pub buffer_frames: u32,
    /// The first buffer's address and each buffer's length, so the extent the
    /// device may write into can be checked rather than assumed.
    pub first_buffer_address: u64,
    pub buffer_length: u32,
    /// The available ring's index after publication.
    pub available_index: u16,
    /// Empty when the driver declared itself ready and announced the queue,
    /// otherwise why it did not.
    pub ready_refusal: &'static str,
    /// Whether this kernel set DRIVER_OK, and the status the device reported
    /// afterwards. Separate so the claim is the device's and not ours.
    pub driver_ok: bool,
    pub ready_status: u8,
    /// Where the queue's doorbell was, and the offset the device published
    /// for it, so the arithmetic can be rechecked rather than trusted.
    pub notify_offset: u16,
    pub notify_written_at: u32,
    pub queue_announced: bool,
    /// What the device had done when the probe stopped looking: the used
    /// ring's index, and whether the first buffer still reads as cleared.
    pub used_index: u16,
    pub first_buffer_clear: bool,
    /// The device's status after it was told the queue has entries.
    ///
    /// This is a tripwire, not a confirmation. A device that rejects a queue
    /// raises NEEDS_RESET or FAILED, and that would show here. A clean status
    /// does **not** mean the descriptors are well formed: publishing an
    /// available index past the end of the queue was measured to leave the
    /// status at 0xf, because a device with no traffic never examines the
    /// ring at all. Read it as "the device has not complained", and nothing
    /// more.
    pub status_after_notify: u8,
    pub device_rejected_queue: bool,
    /// The address the device published for itself, when it described a
    /// device-specific configuration and agreed the feature that makes the
    /// address meaningful. Empty when it did not.
    pub device_base: u64,
    pub device_length: u32,
    pub mac_known: bool,
    pub mac: [u8; 6],
    /// Empty when a frame was handed over, otherwise why it was not.
    pub transmit_refusal: &'static str,
    /// The transmit queue, which is queue one for a network device.
    pub transmit_queue_size: u16,
    pub transmit_queue_enabled: bool,
    pub transmit_descriptor_address: u64,
    pub transmit_used_address: u64,
    /// The frame itself: where it is, how long the device was told it is, and
    /// the doorbell its queue was announced at.
    pub frame_address: u64,
    pub frame_length: u32,
    pub transmit_notify_offset: u16,
    pub transmit_notify_written_at: u32,
    /// What the device did with it. `transmit_used_index` is the device's own
    /// count of completions; the rest is the first entry it published.
    pub transmit_used_index: u16,
    pub transmit_completed: bool,
    pub transmit_descriptor_returned: u16,
    pub transmit_bytes_written: u32,
    pub transmit_used_refusal: &'static str,
    /// How many times the used ring was read before the device had answered.
    pub transmit_polls: u32,
    /// What arrived, if anything did. A reply to the frame above is traffic
    /// this kernel caused, so it is read rather than treated as impossible.
    pub receive_completed: bool,
    pub receive_descriptor: u16,
    pub receive_written: u32,
    pub receive_used_refusal: &'static str,
    /// The arrived frame's own fields, read from the buffer the device wrote
    /// into: who it was addressed to, what it carries, and what it says.
    pub receive_addressed_to_us: bool,
    pub receive_ethertype: u16,
    pub receive_arp_operation: u16,
    /// How many exchanges were wanted and how many finished. Fewer finished
    /// than wanted means the datapath stalled, and where it stalled is in one
    /// of the refusals above.
    pub exchanges_wanted: u16,
    pub exchanges_completed: u16,
    /// How many of those drew an ARP reply.
    pub replies_received: u16,
    /// How many distinct receive buffers the device filled, and how many times
    /// it filled one it had filled before. With more exchanges than buffers, a
    /// reuse count of zero would mean the buffers were never given back.
    pub buffers_in_use: u16,
    pub descriptors_reused: u16,
    /// The gateway's hardware address, learned from the ARP reply rather than
    /// assumed. Without it there is nobody to address a packet to.
    pub gateway_known: bool,
    pub gateway: [u8; 6],
    /// Empty when a reply to the echo request was read, otherwise why not.
    pub echo_refusal: &'static str,
    pub echo_sent: bool,
    pub echo_answered: bool,
    /// What the answer said about itself, matched against what was asked.
    pub echo_identifier: u16,
    pub echo_sequence: u16,
    pub echo_payload_intact: bool,
    /// How many bytes of reply arrived, and how many reads it took.
    pub echo_bytes_returned: u32,
    pub echo_polls: u32,
    /// Empty when a server offered an address, otherwise why it did not.
    pub address_refusal: &'static str,
    pub address_asked: bool,
    pub address_offered: bool,
    /// The address a server offered, which is this interface's to use.
    pub internet_address: [u8; 4],
    pub address_transaction: u32,
    pub address_polls: u32,
    /// The server that made the offer, and whether it named itself.
    pub address_server: [u8; 4],
    pub address_server_named: bool,
    /// Whether the offer was claimed and the claim granted. An offer alone is
    /// a reservation: until it is claimed and acknowledged a server may give
    /// the address to somebody else.
    pub address_claimed: bool,
    pub address_acknowledged: bool,
    /// Whether the echo below was sent from the granted address rather than
    /// from a constant.
    pub echo_from_granted: bool,
    /// Reading a file from a server: the first inbound data whose shape this
    /// kernel did not dictate, and so the first real check of a checksum
    /// somebody else computed.
    pub file_refusal: &'static str,
    pub file_asked: bool,
    pub file_complete: bool,
    /// How many bytes arrived, how many blocks they came in, and a sum over
    /// the whole of them. The sum is what lets the file be compared with the
    /// one the server was given, byte for byte, without carrying it in a
    /// record.
    pub file_bytes: u32,
    pub file_blocks: u32,
    pub file_sum: u16,
    /// The port the server chose for this transfer, which is not the port it
    /// was asked on.
    pub file_port: u16,
    pub file_polls: u32,
}

/// A virtio common configuration structure reached through the identity map.
///
/// Every read and write is bounded by the window, and a refused access reports
/// the device as failed rather than returning a value that was never read: a
/// handshake that continued on an invented status would be worse than one that
/// stops.
struct mapped_common {
    window: device_window,
}

impl common_configuration for mapped_common {
    fn status(&mut self) -> u8 {
        self.window.read8(device_status).unwrap_or(0x80)
    }

    fn set_status(&mut self, value: u8) {
        self.window.write8(device_status, value);
    }

    fn device_features(&mut self, select: u32) -> u32 {
        if !self.window.write32(device_feature_select, select) {
            return 0;
        }
        self.window.read32(device_feature).unwrap_or(0)
    }

    fn set_driver_features(&mut self, select: u32, value: u32) {
        if self.window.write32(driver_feature_select, select) {
            self.window.write32(driver_feature, value);
        }
    }
}

const fn handshake_named(error: virtio_error) -> &'static str {
    match error {
        virtio_error::reset_refused => "reset_refused",
        virtio_error::version_absent => "version_absent",
        virtio_error::required_feature_absent => "required_feature_absent",
        virtio_error::features_refused => "features_refused",
        virtio_error::reset_requested => "reset_requested",
        virtio_error::device_failed => "device_failed",
    }
}

const fn named(kind: structure_kind) -> &'static str {
    match kind {
        structure_kind::common => "common",
        structure_kind::notify => "notify",
        structure_kind::interrupt_status => "interrupt_status",
        structure_kind::device => "device",
        structure_kind::configuration_access => "configuration_access",
        structure_kind::shared_memory => "shared_memory",
    }
}

/// A refusal becomes a fixed pair of words, so a log line never carries a
/// message that moves when the code is rearranged.
const fn refused(error: prepare_error) -> (&'static str, &'static str) {
    match error {
        prepare_error::absent => ("absent", ""),
        prepare_error::ambiguous => ("ambiguous", ""),
        prepare_error::unstable => ("unstable", ""),
        prepare_error::structure_absent(kind) => ("structure_absent", named(kind)),
        prepare_error::structure_ambiguous(kind) => ("structure_ambiguous", named(kind)),
        prepare_error::region_absent(kind) => ("region_absent", named(kind)),
        prepare_error::region_not_memory(kind) => ("region_not_memory", named(kind)),
        prepare_error::outside_region(kind) => ("outside_region", named(kind)),
    }
}

fn reported(
    result: Result<super::virtio_network::prepared, prepare_error>,
) -> virtio_network_report {
    match result {
        Ok(ready) => virtio_network_report {
            found: true,
            refusal: "",
            refused_structure: "",
            address: ready.address,
            common_base: ready.common.base,
            common_length: ready.common.length,
            notify_base: ready.notify.base,
            notify_length: ready.notify.length,
            notify_multiplier: ready.notify_multiplier,
            // Absent is reported as zero rather than refused: a device that
            // describes no configuration of its own is still one this kernel
            // can drive, it just cannot be asked what it published.
            device_base: ready.device.map_or(0, |placed| placed.base),
            device_length: ready.device.map_or(0, |placed| placed.length),
            decode_enabled_here: false,
            handshake_refusal: "",
            agreed_features: 0,
            status: 0,
            bus_master_on: false,
            queue_size: 0,
            queue_total_length: 0,
            install_refusal: "",
            queue_frames: 0,
            descriptor_address: 0,
            available_address: 0,
            used_address: 0,
            queue_enabled: false,
            bus_master_granted: false,
            offer_refusal: "",
            buffers_offered: 0,
            buffer_frames: 0,
            first_buffer_address: 0,
            buffer_length: 0,
            available_index: 0,
            ready_refusal: "",
            driver_ok: false,
            ready_status: 0,
            notify_offset: 0,
            notify_written_at: 0,
            queue_announced: false,
            used_index: 0,
            first_buffer_clear: false,
            status_after_notify: 0,
            device_rejected_queue: false,
            mac_known: false,
            mac: [0; 6],
            transmit_refusal: "",
            transmit_queue_size: 0,
            transmit_queue_enabled: false,
            transmit_descriptor_address: 0,
            transmit_used_address: 0,
            frame_address: 0,
            frame_length: 0,
            transmit_notify_offset: 0,
            transmit_notify_written_at: 0,
            transmit_used_index: 0,
            transmit_completed: false,
            transmit_descriptor_returned: 0,
            transmit_bytes_written: 0,
            transmit_used_refusal: "",
            transmit_polls: 0,
            receive_completed: false,
            receive_descriptor: 0,
            receive_written: 0,
            receive_used_refusal: "",
            receive_addressed_to_us: false,
            receive_ethertype: 0,
            receive_arp_operation: 0,
            exchanges_wanted: 0,
            exchanges_completed: 0,
            replies_received: 0,
            buffers_in_use: 0,
            descriptors_reused: 0,
            gateway_known: false,
            gateway: [0; 6],
            echo_refusal: "",
            echo_sent: false,
            echo_answered: false,
            echo_identifier: 0,
            echo_sequence: 0,
            echo_payload_intact: false,
            echo_bytes_returned: 0,
            echo_polls: 0,
            address_refusal: "",
            address_asked: false,
            address_offered: false,
            internet_address: [0; 4],
            address_transaction: 0,
            address_polls: 0,
            address_server: [0; 4],
            address_server_named: false,
            address_claimed: false,
            address_acknowledged: false,
            echo_from_granted: false,
            file_refusal: "",
            file_asked: false,
            file_complete: false,
            file_bytes: 0,
            file_blocks: 0,
            file_sum: 0,
            file_port: 0,
            file_polls: 0,
        },
        Err(error) => {
            let (refusal, refused_structure) = refused(error);
            virtio_network_report {
                found: false,
                refusal,
                refused_structure,
                address: 0,
                common_base: 0,
                common_length: 0,
                notify_base: 0,
                notify_length: 0,
                notify_multiplier: 0,
                decode_enabled_here: false,
                handshake_refusal: "",
                agreed_features: 0,
                status: 0,
                bus_master_on: false,
                queue_size: 0,
                queue_total_length: 0,
                install_refusal: "",
                queue_frames: 0,
                descriptor_address: 0,
                available_address: 0,
                used_address: 0,
                queue_enabled: false,
                bus_master_granted: false,
                offer_refusal: "",
                buffers_offered: 0,
                buffer_frames: 0,
                first_buffer_address: 0,
                buffer_length: 0,
                available_index: 0,
                ready_refusal: "",
                driver_ok: false,
                ready_status: 0,
                notify_offset: 0,
                notify_written_at: 0,
                queue_announced: false,
                used_index: 0,
                first_buffer_clear: false,
                status_after_notify: 0,
                device_rejected_queue: false,
                device_base: 0,
                device_length: 0,
                mac_known: false,
                mac: [0; 6],
                transmit_refusal: "",
                transmit_queue_size: 0,
                transmit_queue_enabled: false,
                transmit_descriptor_address: 0,
                transmit_used_address: 0,
                frame_address: 0,
                frame_length: 0,
                transmit_notify_offset: 0,
                transmit_notify_written_at: 0,
                transmit_used_index: 0,
                transmit_completed: false,
                transmit_descriptor_returned: 0,
                transmit_bytes_written: 0,
                transmit_used_refusal: "",
                transmit_polls: 0,
                receive_completed: false,
                receive_descriptor: 0,
                receive_written: 0,
                receive_used_refusal: "",
                receive_addressed_to_us: false,
                receive_ethertype: 0,
                receive_arp_operation: 0,
                exchanges_wanted: 0,
                exchanges_completed: 0,
                replies_received: 0,
                buffers_in_use: 0,
                descriptors_reused: 0,
                gateway_known: false,
                gateway: [0; 6],
                echo_refusal: "",
                echo_sent: false,
                echo_answered: false,
                echo_identifier: 0,
                echo_sequence: 0,
                echo_payload_intact: false,
                echo_bytes_returned: 0,
                echo_polls: 0,
                address_refusal: "",
                address_asked: false,
                address_offered: false,
                internet_address: [0; 4],
                address_transaction: 0,
                address_polls: 0,
                address_server: [0; 4],
                address_server_named: false,
                address_claimed: false,
                address_acknowledged: false,
                echo_from_granted: false,
                file_refusal: "",
                file_asked: false,
                file_complete: false,
                file_bytes: 0,
                file_blocks: 0,
                file_sum: 0,
                file_port: 0,
                file_polls: 0,
            }
        }
    }
}

#[cfg(not(test))]
struct ports;

#[cfg(not(test))]
impl configuration_access for ports {
    fn read(&mut self, address: u32) -> u32 {
        use core::arch::asm;
        // SAFETY: the caller runs on the single bootstrap processor with
        // interrupts masked and no competing user of the selector, as
        // ADR 0288 requires. Only the address latch is written here and the
        // data port is read.
        unsafe {
            let value: u32;
            asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") address, options(nostack, preserves_flags));
            asm!("in eax, dx", in("dx") 0xcfcu16, out("eax") value, options(nostack, preserves_flags));
            value
        }
    }

    fn write(&mut self, address: u32, value: u32) {
        use core::arch::asm;
        // SAFETY: as above. The measurement writes only registers it has just
        // read and restores each one, and it never enables decoding or bus
        // mastering; see ADR 0288.
        unsafe {
            asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") address, options(nostack, preserves_flags));
            asm!("out dx, eax", in("dx") 0xcfcu16, in("eax") value, options(nostack, preserves_flags));
        }
    }
}

/// Probe for one virtio network function and report what was found.
///
/// Must run on the bootstrap processor with interrupts masked. The selector
/// latch is saved and restored around the whole probe, because other code
/// reads it without expecting another user, and the measurement leaves it
/// pointing somewhere of its own choosing.
/// Bring the device far enough to agree a feature set, once it is prepared.
///
/// Memory decoding is switched on when the firmware left it off, because a
/// device that does not answer for its own registers cannot be driven at all
/// and every read of them returns all ones. That is the whole escalation:
/// decoding lets the processor reach the device, and nothing more. Bus
/// mastering, which would let the device reach host memory, is never set, and
/// is reported so the difference is visible rather than asserted.
///
/// The handshake stops short of DRIVER_OK, so the device is left agreed with
/// and not in use.
#[cfg(not(test))]
fn agree(report: &mut virtio_network_report, access: &mut ports) {
    let current = access.read(report.address | command);
    if current & memory_space == 0 {
        access.write(report.address | command, current | memory_space);
        report.decode_enabled_here = true;
    }
    report.bus_master_on = access.read(report.address | command) & bus_master != 0;

    // The region must be one a pointer can be formed to, and long enough to
    // hold the registers the handshake touches.
    if report.common_length < handshake_bytes {
        report.handshake_refusal = "region_too_short";
        return;
    }
    let Some(window) = device_window::new(report.common_base, report.common_length) else {
        report.handshake_refusal = "region_unreachable";
        return;
    };
    let mut configuration = mapped_common { window };
    match negotiate(network_mac, version_1, &mut configuration) {
        Ok(agreed) => report.agreed_features = agreed,
        Err(error) => report.handshake_refusal = handshake_named(error),
    }
    report.status = configuration.status();
    if !report.handshake_refusal.is_empty() {
        return;
    }
    // The queue registers are readable once the driver has declared itself,
    // which the handshake has just done. Selecting a queue and reading its
    // size tells a driver how large a region it would have to find; nothing
    // is allocated here and the device is told nothing.
    if report.common_length >= queue_query_bytes
        && configuration.window.write16(queue_select, 0)
        && let Some(size) = configuration.window.read16(queue_size)
    {
        report.queue_size = size;
        report.queue_total_length = layout(size).map_or(0, |laid| laid.total_length);
    }
}

/// Give the device a queue and let it reach host memory.
///
/// This is the step the whole sequence has been leading to, and the first one
/// that cannot be undone by putting a register back. The order is the point:
///
///   1. take frames, and clear them, before the device knows they exist;
///   2. tell the device the three addresses and read every one back;
///   3. enable the queue and confirm the device agrees it is enabled;
///   4. only then grant bus mastering.
///
/// Nothing before step four lets the device write anywhere. If any step
/// refuses, the grant does not happen, and a queue that was enabled without
/// bus mastering is inert: the device has an address it is not permitted to
/// use. That is the failure this ordering is chosen to leave behind.
///
/// The frames are never released. `frame_lease` has no `Drop` and release is
/// explicit, so letting the lease fall out of scope leaves them owned for the
/// life of the kernel. That is deliberate: the device may write to them
/// whenever it likes from step four onwards, so they must never be handed to
/// anything else. Freeing them would be the bug, not the leak.
#[cfg(not(test))]
fn gate(report: &mut virtio_network_report, access: &mut ports) {
    use crate::memory::{self, physical::frame_purpose, physical::frame_size};

    if report.queue_size == 0 || report.queue_total_length == 0 {
        report.install_refusal = "no_queue_to_install";
        return;
    }
    if report.common_length < install_bytes {
        report.install_refusal = "region_too_short";
        return;
    }
    let Some(window) = device_window::new(report.common_base, report.common_length) else {
        report.install_refusal = "region_unreachable";
        return;
    };

    let bytes = frame_size as usize;
    let Some(rounded) = (report.queue_total_length as usize).checked_next_multiple_of(bytes) else {
        report.install_refusal = "queue_length_overflow";
        return;
    };
    let frames = rounded / bytes;

    // One whole frame of alignment is more than any structure needs; the
    // descriptor table's sixteen bytes is the strictest and a frame satisfies
    // it, which keeps the layout's own alignment check from ever being the
    // thing that fails here.
    let taken = memory::with_frame_allocator(|allocator| {
        // SAFETY: the extent is handed to the clearing callback alone, which
        // clears it completely and verifies the clear by reading it back.
        unsafe {
            allocator.allocate_with(frames, 1, frame_purpose::data, |range| {
                memory::clear_and_verify(range)
            })
        }
    });
    let lease = match taken {
        Ok(Ok(lease)) => lease,
        Ok(Err(_)) => {
            report.install_refusal = "allocation_refused";
            return;
        }
        Err(_) => {
            report.install_refusal = "allocator_unavailable";
            return;
        }
    };
    let Some(range) = lease.range() else {
        report.install_refusal = "lease_inactive";
        return;
    };
    report.queue_frames = frames as u32;

    let Ok(length) = u32::try_from(range.length) else {
        report.install_refusal = "extent_too_long";
        return;
    };
    let laid = match install(0, report.queue_size, range.base, length, &window) {
        Ok(ready) => {
            report.descriptor_address = ready.descriptor_address;
            report.available_address = ready.available_address;
            report.used_address = ready.used_address;
            report.queue_enabled = true;
            ready.laid
        }
        Err(error) => {
            report.install_refusal = install_named(error);
            return;
        }
    };

    // The queue is in place and the device has confirmed it. Only now may the
    // device be allowed to reach memory at all.
    let current = access.read(report.address | command);
    if current & bus_master == 0 {
        access.write(report.address | command, current | bus_master);
        report.bus_master_granted = true;
    }
    report.bus_master_on = access.read(report.address | command) & bus_master != 0;
    if !report.bus_master_on {
        // Describing buffers for a device that cannot reach them would be
        // writing a table nothing will ever read.
        report.offer_refusal = "not_bus_mastering";
        return;
    }
    // The queue's three structures live in the frames taken above, not in the
    // device's configuration region: a window over the wrong one aims the
    // descriptor writes at the device's own registers.
    let Some(queue) = device_window::new(range.base, length) else {
        report.offer_refusal = "queue_unreachable";
        return;
    };
    let Some(registers) = device_window::new(report.common_base, report.common_length) else {
        report.offer_refusal = "region_unreachable";
        return;
    };
    let mut configuration = mapped_common { window: registers };
    offer(report, &queue, laid, &mut configuration);
}

/// The number of receive buffers offered.
///
/// One frame each, and few of them: this is the first offer and nothing yet
/// consumes what arrives, so a deep ring would only mean more memory a device
/// may write into for no more evidence. The queue holds 256, and the ring is
/// filled from zero, so this leaves most of the table empty and says so.
#[cfg(not(test))]
const offered_buffers: usize = 4;

/// Give the device somewhere to put a packet.
///
/// The descriptors and the ring are written, but `DRIVER_OK` is still unset,
/// so the device is not permitted to look at any of it yet. That is what keeps
/// this step inert: the buffers are described and offered, and nothing can
/// have been written into them, which is why the record can say they are
/// empty and be believed.
#[cfg(not(test))]
fn offer(
    report: &mut virtio_network_report,
    queue: &device_window,
    laid: super::virtqueue::queue_layout,
    configuration: &mut mapped_common,
) {
    use crate::memory::{self, physical::frame_purpose, physical::frame_size};

    // Each buffer is one frame: more than a packet needs, and the smallest
    // extent the allocator hands out, so the two agree without arithmetic.
    let taken = memory::with_frame_allocator(|allocator| {
        // SAFETY: the extent is handed to the clearing callback alone, which
        // clears it completely and verifies the clear by reading it back.
        unsafe {
            allocator.allocate_with(offered_buffers, 1, frame_purpose::data, |range| {
                memory::clear_and_verify(range)
            })
        }
    });
    let lease = match taken {
        Ok(Ok(lease)) => lease,
        Ok(Err(_)) => {
            report.offer_refusal = "allocation_refused";
            return;
        }
        Err(_) => {
            report.offer_refusal = "allocator_unavailable";
            return;
        }
    };
    let Some(range) = lease.range() else {
        report.offer_refusal = "lease_inactive";
        return;
    };
    report.buffer_frames = offered_buffers as u32;

    let mut buffers = [buffer {
        address: 0,
        length: 0,
        writable: true,
    }; offered_buffers];
    for (index, slot) in buffers.iter_mut().enumerate() {
        *slot = buffer {
            address: range.base + index as u64 * frame_size,
            length: frame_size as u32,
            writable: true,
        };
    }
    report.first_buffer_address = buffers[0].address;
    report.buffer_length = frame_size as u32;

    match fill(&laid, &buffers, queue) {
        Ok(done) => {
            report.buffers_offered = done.descriptors;
            report.available_index = done.available_index;
        }
        Err(error) => {
            report.offer_refusal = fill_named(error);
            return;
        }
    }
    let sending = transmit(report, configuration);
    declare_ready(report, queue, &laid, configuration, sending);
}

/// Select a queue and read the size the device reports for it.
///
/// Selection is a write the device answers through a different register, so
/// the size is read after the select and belongs to whichever queue the
/// select named. A device that reports zero has no such queue.
#[cfg(not(test))]
fn select_queue_size(configuration: &mut mapped_common, index: u16) -> Option<u16> {
    if !configuration.window.write16(queue_select, index) {
        return None;
    }
    match configuration.window.read16(queue_size) {
        Some(0) | None => None,
        Some(size) => Some(size),
    }
}

/// Take frames and clear them, returning where they are and how long.
///
/// The lease is deliberately dropped without release: `frame_lease` has no
/// `Drop`, so the frames stay owned for the kernel's life, which is what makes
/// handing them to a device safe. ADR 0315 settled this.
#[cfg(not(test))]
fn take_cleared(frames: usize) -> Option<(u64, u32)> {
    use crate::memory::{self, physical::frame_purpose, physical::frame_size};

    let taken = memory::with_frame_allocator(|allocator| {
        // SAFETY: the extent is handed to the clearing callback alone, which
        // clears it completely and verifies the clear by reading it back.
        unsafe {
            allocator.allocate_with(frames, 1, frame_purpose::data, |range| {
                memory::clear_and_verify(range)
            })
        }
    });
    let lease = match taken {
        Ok(Ok(lease)) => lease,
        _ => return None,
    };
    let range = lease.range()?;
    Some((range.base, (frames * frame_size as usize) as u32))
}

/// The queue this kernel sends on, and the frame it sends.
///
/// A network device's queue one is its transmit queue. It is installed and
/// filled here, before the driver declares itself ready, because the
/// specification has a device read a queue only after that and this kernel has
/// nothing to gain by announcing a queue it has not finished setting up.
///
/// The frame is one ARP request, which is the smallest well-formed thing a
/// host can say on an Ethernet segment. Nothing reads a reply: the point is
/// whether the device takes the descriptor and reports it back, which is the
/// first evidence available that a device read anything this kernel wrote.
#[cfg(not(test))]
fn transmit(
    report: &mut virtio_network_report,
    configuration: &mut mapped_common,
) -> Option<(super::virtqueue::queue_layout, u64, u32)> {
    use super::virtqueue::layout;
    use super::virtqueue_install::install;
    use crate::memory::physical::frame_size;

    const transmit_queue: u16 = 1;

    // What the device published about itself. The MAC is meaningful only
    // because VIRTIO_NET_F_MAC was agreed; without it the six bytes are
    // whatever the device felt like, so the feature is checked and not the
    // structure's mere presence.
    const mac_feature: u64 = 1 << 5;
    if report.agreed_features & mac_feature != 0
        && report.device_base != 0
        && let Some(configuration_window) =
            device_window::new(report.device_base, report.device_length)
    {
        let mut address = [0u8; 6];
        let mut whole = true;
        for (index, byte) in address.iter_mut().enumerate() {
            match configuration_window.read8(index as u32) {
                Some(read) => *byte = read,
                None => whole = false,
            }
        }
        if whole {
            report.mac = address;
            report.mac_known = true;
        }
    }
    if !report.mac_known {
        // A frame whose source is not this interface is one a receiver may
        // discard, and one this kernel has no business putting on a wire.
        report.transmit_refusal = "mac_unknown";
        return None;
    }

    // The transmit queue's own size, which the device reports per queue and
    // need not match the receive queue's.
    let Some(size) = select_queue_size(configuration, transmit_queue) else {
        report.transmit_refusal = "queue_size_unreadable";
        return None;
    };
    report.transmit_queue_size = size;
    let Some(laid) = layout(size) else {
        report.transmit_refusal = "queue_unlayoutable";
        return None;
    };

    // One allocation for the queue and one for the frame, each cleared. The
    // queue's frames are never released, as the receive queue's are not.
    let frames = (laid.total_length as usize).div_ceil(frame_size as usize);
    let Some(queue_range) = take_cleared(frames) else {
        report.transmit_refusal = "queue_allocation_refused";
        return None;
    };
    let Some(frame_range) = take_cleared(1) else {
        report.transmit_refusal = "frame_allocation_refused";
        return None;
    };

    let installed = match install(
        transmit_queue,
        size,
        queue_range.0,
        queue_range.1,
        &configuration.window,
    ) {
        Ok(done) => done,
        Err(error) => {
            report.transmit_refusal = install_named(error);
            return None;
        }
    };
    report.transmit_descriptor_address = installed.descriptor_address;
    report.transmit_used_address = installed.used_address;
    report.transmit_queue_enabled = true;

    // The frame, written into its own frame and described read-only. The
    // device is told the frame's length and not the buffer's, or it would
    // transmit whatever followed.
    let Some(into) = device_window::new(frame_range.0, frame_range.1) else {
        report.transmit_refusal = "frame_unreachable";
        return None;
    };
    let mut bytes = [0u8; transmit_bytes];
    // 10.0.2.15 asking after 10.0.2.2: what a user-mode backend hands out and
    // the gateway it names. Neither is reachable here, and nothing waits for
    // an answer.
    let length = match build(&mut bytes, report.mac, [10, 0, 2, 15], [10, 0, 2, 2]) {
        Ok(length) => length,
        Err(_) => {
            report.transmit_refusal = "frame_too_short";
            return None;
        }
    };
    for (index, byte) in bytes.iter().enumerate() {
        if !into.write8(index as u32, *byte) {
            report.transmit_refusal = "frame_write_refused";
            return None;
        }
    }
    report.frame_address = frame_range.0;
    report.frame_length = length as u32;

    let Some(queue_window) = device_window::new(queue_range.0, queue_range.1) else {
        report.transmit_refusal = "queue_unreachable";
        return None;
    };
    let sending = [buffer {
        address: frame_range.0,
        length: length as u32,
        writable: false,
    }];
    if let Err(error) = fill(&laid, &sending, &queue_window) {
        report.transmit_refusal = fill_named(error);
        return None;
    }
    Some((laid, queue_range.0, queue_range.1))
}

/// Declare the driver ready and announce the queue.
///
/// This is the step the specification has been holding back. Until `DRIVER_OK`
/// is set a device must not look at a queue; after it, the device may read the
/// descriptors, take the buffers and write into them whenever it likes. Every
/// claim this sequence has made about those buffers being untouched stops
/// being guaranteed here, which is why the state is read once more afterwards
/// and reported rather than assumed.
///
/// `ready` itself was written and host-tested two records ago and has never
/// run against a device until now.
#[cfg(not(test))]
fn declare_ready(
    report: &mut virtio_network_report,
    queue: &device_window,
    laid: &super::virtqueue::queue_layout,
    configuration: &mut mapped_common,
    sending: Option<(super::virtqueue::queue_layout, u64, u32)>,
) {
    // Select the receive queue before reading its notification offset. The
    // offset register answers for whichever queue is selected, and the
    // transmit setup leaves queue one selected, so reading without selecting
    // reports the wrong queue's doorbell. The first live run did exactly
    // that, and the record is what showed it.
    if !configuration.window.write16(queue_select, 0) {
        report.ready_refusal = "queue_select_refused";
        return;
    }
    let Some(offset) = configuration.window.read16(queue_notify_off) else {
        report.ready_refusal = "notify_offset_unreadable";
        return;
    };
    report.notify_offset = offset;

    if let Err(error) = ready(configuration) {
        report.ready_refusal = handshake_named(error);
        return;
    }
    // The device's own account of its status, not this kernel's.
    let status = configuration.status();
    report.ready_status = status;
    report.driver_ok = status & driver_ok != 0;
    if !report.driver_ok {
        report.ready_refusal = "driver_ok_not_held";
        return;
    }

    let Some(region) = device_window::new(report.notify_base, report.notify_length) else {
        report.ready_refusal = "notify_region_unreachable";
        return;
    };
    match notify(&region, offset, report.notify_multiplier, 0) {
        Ok(at) => {
            report.notify_written_at = at;
            report.queue_announced = true;
        }
        Err(error) => {
            report.ready_refusal = notify_named(error);
            return;
        }
    }

    // What the device had done when this stopped looking. On a backend with
    // no traffic nothing should have arrived, so the used ring should still
    // count nothing and the first buffer should still read as cleared. Both
    // are reported rather than asserted: this is the first moment the device
    // is permitted to change either.
    report.used_index = queue.read16(laid.used_offset + 2).unwrap_or(u16::MAX);
    report.first_buffer_clear = match device_window::new(report.first_buffer_address, 8) {
        Some(head) => head.read64(0) == Some(0),
        None => false,
    };

    // Everything from here is an exchange: send, wait, read what came back,
    // and offer the buffer again. It is run more times than there are receive
    // buffers, which is the only way to tell a queue that works from a queue
    // that works once.
    if let Some((sending, base, length)) = sending {
        exchange(
            report,
            queue,
            laid,
            &sending,
            base,
            length,
            configuration,
            &region,
        );
    }

    // Whether the device has complained. A device that rejects a queue raises
    // NEEDS_RESET or FAILED, so this catches that; it does not establish the
    // converse. A deliberately malformed available index was measured to leave
    // the status at 0xf, because a device with no traffic never reads the
    // ring. The descriptors are established by the host tests and by the
    // verification recomputing every offset, not by this.
    let after = configuration.status();
    report.status_after_notify = after;
    report.device_rejected_queue = after & (needs_reset | failed) != 0 || after & driver_ok == 0;
}

#[cfg(not(test))]
pub fn probe() -> virtio_network_report {
    use core::arch::asm;
    // SAFETY: single bootstrap processor, interrupts masked. The latch is read
    // first and put back last so the probe leaves no trace in it, matching
    // what display_pci already does.
    unsafe {
        let before: u32;
        asm!("in eax, dx", in("dx") 0xcf8u16, out("eax") before, options(nostack, preserves_flags));
        let mut access = ports;
        let mut report = reported(prepare(&mut access));
        if report.found {
            agree(&mut report, &mut access);
            // The gate only runs on a device that finished the handshake and
            // offered a queue. Everything up to here is readable or
            // restorable; the gate is not.
            if report.handshake_refusal.is_empty() {
                gate(&mut report, &mut access);
            }
        }
        asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") before, options(nostack, preserves_flags));
        report
    }
}

/// Send, wait, read the reply, and offer the buffer again -- repeatedly.
///
/// The number of exchanges is deliberately larger than the number of receive
/// buffers. With four buffers and eight exchanges, the last four replies can
/// only land if the buffers the first four used were offered again, so the
/// count is itself the evidence that refilling works. A queue that only worked
/// once would stall partway through and report how far it got.
///
/// Each wait is bounded and every poll is counted, because a completion is the
/// device's doing and a wait that reports its own length cannot be mistaken
/// for an instant answer.
#[cfg(not(test))]
#[allow(clippy::too_many_arguments)]
fn exchange(
    report: &mut virtio_network_report,
    receive_window: &device_window,
    receive: &super::virtqueue::queue_layout,
    sending: &super::virtqueue::queue_layout,
    base: u64,
    length: u32,
    configuration: &mut mapped_common,
    region: &device_window,
) {
    use super::virtqueue_rings::republish;

    /// More exchanges than there are receive buffers, so the later replies
    /// cannot land without the earlier buffers coming back.
    const exchanges: u16 = 8;
    /// A bounded wait. The device answered within one read on most runs and
    /// within about a thousand on others, so this leaves generous room while
    /// still ending.
    const attempts: u32 = 2_000_000;

    let Some(transmit_window) = device_window::new(base, length) else {
        report.transmit_used_refusal = "transmit_queue_unreachable";
        return;
    };

    // Each queue's doorbell, read once with its own queue selected. Reading
    // without selecting reports whichever queue was selected last, which is a
    // mistake this probe has already made once.
    let Some(transmit_doorbell) = doorbell_of(configuration, 1) else {
        report.transmit_used_refusal = "transmit_notify_offset_unreadable";
        return;
    };
    report.transmit_notify_offset = transmit_doorbell;

    let mut sent = 0u16;
    let mut received = 0u16;
    let mut seen = [false; offered_buffers];
    for round in 0..exchanges {
        // After the first, the transmit descriptor has to be offered again:
        // the device returned it, and the index is what makes it new.
        if round > 0
            && let Err(error) = republish(sending, &transmit_window, 0)
        {
            report.transmit_used_refusal = fill_named(error);
            break;
        }
        match notify(region, transmit_doorbell, report.notify_multiplier, 1) {
            Ok(at) => report.transmit_notify_written_at = at,
            Err(error) => {
                report.transmit_used_refusal = notify_named(error);
                break;
            }
        }

        // The frame's completion. `sent` is how many this kernel has already
        // accounted for, so the wait is for the device to pass it.
        let Some(index) = wait_past(sending, &transmit_window, sent, attempts, report) else {
            report.transmit_used_refusal = "transmit_never_completed";
            break;
        };
        report.transmit_used_index = index;
        match entry(
            sending,
            &transmit_window,
            sent % sending.size,
            report.frame_length,
        ) {
            Ok(done) => {
                report.transmit_descriptor_returned = done.descriptor;
                report.transmit_bytes_written = done.written;
                report.transmit_completed = true;
            }
            Err(error) => {
                report.transmit_used_refusal = used_named(error);
                break;
            }
        }
        sent = sent.wrapping_add(1);
        report.exchanges_completed = sent;

        // The reply. Nothing here waits on a particular buffer: the device
        // chooses which of the offered descriptors to fill, and which one it
        // chose is the thing worth reporting.
        let Some(index) = wait_past(receive, receive_window, received, attempts, report) else {
            report.receive_used_refusal = "receive_never_arrived";
            break;
        };
        report.used_index = index;
        let done = match entry(
            receive,
            receive_window,
            received % receive.size,
            report.buffer_length,
        ) {
            Ok(done) => done,
            Err(error) => {
                report.receive_used_refusal = used_named(error);
                break;
            }
        };
        report.receive_descriptor = done.descriptor;
        report.receive_written = done.written;
        report.receive_completed = true;
        read_arrival(report, done.descriptor, done.written);
        if !report.receive_used_refusal.is_empty() {
            break;
        }
        if report.receive_arp_operation == 2 {
            report.replies_received = report.replies_received.wrapping_add(1);
        }
        // Which buffers have been used, and how often one came round again.
        // With more exchanges than buffers, a reuse count of zero would mean
        // the device was answering into buffers this kernel never re-offered.
        if let Some(slot) = seen.get_mut(done.descriptor as usize) {
            if *slot {
                report.descriptors_reused = report.descriptors_reused.wrapping_add(1);
            }
            *slot = true;
        }

        // Give the buffer back, so there is somewhere for the next reply.
        if let Err(error) = republish(receive, receive_window, done.descriptor) {
            report.receive_used_refusal = fill_named(error);
            break;
        }
        match notify(region, report.notify_offset, report.notify_multiplier, 0) {
            Ok(_) => {}
            Err(error) => {
                report.receive_used_refusal = notify_named(error);
                break;
            }
        }
        received = received.wrapping_add(1);
    }
    report.buffers_in_use = seen.iter().filter(|used| **used).count() as u16;
    report.exchanges_wanted = exchanges;

    // Ask the segment for an address before using one. This runs before the
    // echo because the echo should use what was offered rather than a
    // constant, and because it is the first thing a host does.
    if report.exchanges_completed == exchanges {
        obtain_address(
            report,
            receive_window,
            receive,
            sending,
            &transmit_window,
            region,
            transmit_doorbell,
            received,
        );
    }

    // With the gateway's address learned, there is somebody to address a
    // packet to, which is what the exchange above was for.
    if report.exchanges_completed == exchanges {
        echo(
            report,
            receive_window,
            receive,
            sending,
            &transmit_window,
            region,
            transmit_doorbell,
            received,
        );
    }

    // And last, read a file. This is the only exchange where the server
    // decides what arrives, so it is the only one that checks a sum somebody
    // else computed over bytes this kernel had not seen.
    if report.echo_answered {
        read_file(
            report,
            sending,
            &transmit_window,
            receive,
            receive_window,
            region,
            transmit_doorbell,
            received,
        );
    }
}

/// Ask the segment for an address, and read what a server offers.
///
/// Every address used so far was a constant that happened to match what a
/// user-mode backend hands out. This asks instead. The request goes from no
/// address at all to the broadcast address, which is the only pair a host
/// without an address may use, and the reply is matched to the request by its
/// transaction identifier and this interface's hardware address.
///
/// It is also the first datagram this kernel sends, which makes it the first
/// test of the UDP checksum against something that did not compute it. The
/// host tests cannot catch a wrong pseudo-header, because they check this
/// implementation against itself; a server that ignores the request can.
#[cfg(not(test))]
#[allow(clippy::too_many_arguments)]
fn obtain_address(
    report: &mut virtio_network_report,
    receive_window: &device_window,
    receive: &super::virtqueue::queue_layout,
    sending: &super::virtqueue::queue_layout,
    transmit_window: &device_window,
    region: &device_window,
    transmit_doorbell: u16,
    already_received: u16,
) {
    use super::dynamic_address::{
        address_named, claim_bytes, claim_request, client_port, discover_request, request_bytes,
        server_port,
    };
    use super::virtqueue_rings::republish;

    const attempts: u32 = 2_000_000;
    /// A host with no address sends from nowhere to everyone. These are the
    /// only two addresses the specification allows it to use.
    const nowhere: [u8; 4] = [0, 0, 0, 0];
    const everyone: [u8; 4] = [255, 255, 255, 255];
    const identity: u32 = 0x4558_0001;

    report.address_transaction = identity;

    let mut message = [0u8; request_bytes];
    if let Err(error) = discover_request(&mut message, report.mac, identity) {
        report.address_refusal = address_named(error);
        return;
    }
    // Sent by the same function the claim below uses: one implementation of
    // the layering -- Ethernet, IPv4, UDP, message -- rather than two.
    if let Err(refusal) = send_datagram(
        report,
        sending,
        transmit_window,
        region,
        transmit_doorbell,
        [0xff; 6],
        nowhere,
        everyone,
        client_port,
        server_port,
        &message,
    ) {
        report.address_refusal = refusal;
        return;
    }
    report.address_asked = true;

    // The offer. Anything that is not one is passed over: a segment carries
    // other hosts' traffic, and this kernel's own ARP replies are still
    // arriving behind it.
    let mut waited = already_received;
    for _ in 0..attempts {
        report.address_polls = report.address_polls.wrapping_add(1);
        let Some(index) = published(receive, receive_window) else {
            report.address_refusal = "receive_used_unreadable";
            return;
        };
        if index.wrapping_sub(waited) == 0 {
            core::hint::spin_loop();
            continue;
        }
        let done = match entry(
            receive,
            receive_window,
            waited % receive.size,
            report.buffer_length,
        ) {
            Ok(done) => done,
            Err(error) => {
                report.address_refusal = used_named(error);
                return;
            }
        };
        waited = waited.wrapping_add(1);

        let found = read_datagram(report, done.descriptor, done.written, identity, false);
        let _ = republish(receive, receive_window, done.descriptor);
        let _ = notify(region, report.notify_offset, report.notify_multiplier, 0);
        if found {
            report.address_offered = true;
            break;
        }
    }
    if !report.address_offered {
        report.address_refusal = "never_offered";
        return;
    }

    // An offer is a reservation, not a grant. Claiming it is what makes the
    // address this interface's, and a server is free to give an unclaimed
    // address to somebody else.
    let mut claim = [0u8; claim_bytes];
    if let Err(error) = claim_request(
        &mut claim,
        report.mac,
        identity,
        report.internet_address,
        report.address_server,
    ) {
        report.address_refusal = address_named(error);
        return;
    }
    if let Err(refusal) = send_datagram(
        report,
        sending,
        transmit_window,
        region,
        transmit_doorbell,
        [0xff; 6],
        nowhere,
        everyone,
        client_port,
        server_port,
        &claim,
    ) {
        report.address_refusal = refusal;
        return;
    }
    report.address_claimed = true;

    for _ in 0..attempts {
        report.address_polls = report.address_polls.wrapping_add(1);
        let Some(index) = published(receive, receive_window) else {
            report.address_refusal = "receive_used_unreadable";
            return;
        };
        if index.wrapping_sub(waited) == 0 {
            core::hint::spin_loop();
            continue;
        }
        let done = match entry(
            receive,
            receive_window,
            waited % receive.size,
            report.buffer_length,
        ) {
            Ok(done) => done,
            Err(error) => {
                report.address_refusal = used_named(error);
                return;
            }
        };
        waited = waited.wrapping_add(1);
        let granted = read_datagram(report, done.descriptor, done.written, identity, true);
        let _ = republish(receive, receive_window, done.descriptor);
        let _ = notify(region, report.notify_offset, report.notify_multiplier, 0);
        if granted {
            report.address_acknowledged = true;
            return;
        }
    }
    report.address_refusal = "never_acknowledged";
}

/// Read a file from a server, one block at a time.
///
/// This is the first exchange where the server decides what arrives. Every
/// earlier one either sent bytes and looked for an answer, or read a reply
/// whose every field this kernel had written moments before. Here the server
/// says how many blocks there are and what is in them, so each block's
/// checksum is one this kernel did not compute over bytes it had not seen --
/// which is the half of UDP that [ADR 0321] could not check.
///
/// [ADR 0321]: ../../../../docs/adr/0321-ask-the-segment-for-an-address.md
#[cfg(not(test))]
#[allow(clippy::too_many_arguments)]
fn read_file(
    report: &mut virtio_network_report,
    sending: &super::virtqueue::queue_layout,
    transmit_window: &device_window,
    receive: &super::virtqueue::queue_layout,
    receive_window: &device_window,
    region: &device_window,
    transmit_doorbell: u16,
    already_received: u16,
) {
    use super::file_transfer::{
        acknowledgement, header_bytes as transfer_header, request, request_port, take, transfer,
        transfer_named,
    };
    use super::internet_checksum::checksum;
    use super::virtqueue_rings::republish;

    const attempts: u32 = 2_000_000;
    /// The server a user-mode backend serves files from, which is also its
    /// gateway. Nothing here is reachable off this machine.
    const server: [u8; 4] = [10, 0, 2, 2];
    /// The port this kernel listens on for the transfer. Any port will do:
    /// the server replies to whatever it was asked from.
    const ours: u16 = 50_000;
    /// What the backend is given to serve, and the most of it there is room
    /// for. A file longer than this stops rather than overrunning.
    const name: &[u8] = b"probe.bin";
    const room: usize = 4096;

    // The transfer depends on both of the things learned rather than assumed:
    // the gateway's hardware address, and this kernel's own address.
    if !report.gateway_known {
        report.file_refusal = "gateway_unknown";
        return;
    }
    if !report.address_acknowledged {
        report.file_refusal = "no_granted_address";
        return;
    }

    let mut asking = [0u8; 64];
    let asked = match request(&mut asking, name) {
        Ok(length) => length,
        Err(error) => {
            report.file_refusal = transfer_named(error);
            return;
        }
    };
    if let Err(refusal) = send_datagram(
        report,
        sending,
        transmit_window,
        region,
        transmit_doorbell,
        report.gateway,
        report.internet_address,
        server,
        ours,
        request_port,
        &asking[..asked],
    ) {
        report.file_refusal = refusal;
        return;
    }
    report.file_asked = true;

    let mut file = [0u8; room];
    let mut going = transfer::new();
    let mut waited = already_received;
    for _ in 0..attempts {
        if going.complete {
            break;
        }
        report.file_polls = report.file_polls.wrapping_add(1);
        let Some(index) = published(receive, receive_window) else {
            report.file_refusal = "receive_used_unreadable";
            return;
        };
        if index.wrapping_sub(waited) == 0 {
            core::hint::spin_loop();
            continue;
        }
        let done = match entry(
            receive,
            receive_window,
            waited % receive.size,
            report.buffer_length,
        ) {
            Ok(done) => done,
            Err(error) => {
                report.file_refusal = used_named(error);
                return;
            }
        };
        waited = waited.wrapping_add(1);

        let mut message = [0u8; transfer_header + 512];
        let carried = read_block(report, done.descriptor, done.written, ours, &mut message);
        let _ = republish(receive, receive_window, done.descriptor);
        let _ = notify(region, report.notify_offset, report.notify_multiplier, 0);
        let Some(carried) = carried else {
            continue;
        };

        match take(&mut going, &carried.0, &message[..carried.1], &mut file) {
            Ok(_) => {}
            // A block out of order is the sender retrying, which is its
            // business: the loop waits for the one it is expecting rather
            // than treating a repeat as a failure.
            Err(super::file_transfer::transfer_error::wrong_block) => continue,
            Err(error) => {
                report.file_refusal = transfer_named(error);
                return;
            }
        }
        report.file_blocks = report.file_blocks.wrapping_add(1);
        report.file_port = going.port;

        // Acknowledged to the port the server chose, not the one it was asked
        // on. Sending to the request port instead reaches the part of the
        // server that hands out transfers rather than this transfer, and the
        // exchange stalls.
        let mut saying = [0u8; transfer_header];
        if let Err(error) = acknowledgement(&mut saying, going.block) {
            report.file_refusal = transfer_named(error);
            return;
        }
        if let Err(refusal) = send_datagram(
            report,
            sending,
            transmit_window,
            region,
            transmit_doorbell,
            report.gateway,
            report.internet_address,
            server,
            ours,
            going.port,
            &saying,
        ) {
            report.file_refusal = refusal;
            return;
        }
    }

    if !going.complete {
        report.file_refusal = "never_finished";
        return;
    }
    report.file_complete = true;
    report.file_bytes = going.read as u32;
    // A sum over what arrived, so the record can be compared with the file the
    // server was given without carrying the file itself.
    report.file_sum = checksum(&file[..going.read]);
}

/// Read one block out of a received frame.
///
/// Returns what UDP read, so the caller can learn the port the server chose,
/// and how many bytes of the block were copied out.
#[cfg(not(test))]
fn read_block(
    report: &virtio_network_report,
    descriptor: u16,
    written: u32,
    ours: u16,
    into: &mut [u8],
) -> Option<(super::internet_udp::received, usize)> {
    use super::internet_header;
    use super::internet_udp;
    use super::virtio_network_frame::{ethernet_header_bytes, header_bytes, internet_type};
    use crate::memory::physical::frame_size;

    let at = report.first_buffer_address + u64::from(descriptor) * frame_size;
    let start = (header_bytes + ethernet_header_bytes) as u32;
    if written <= start {
        return None;
    }
    let arrived = device_window::new(at, written)?;
    let frame = header_bytes as u32;
    if arrived.read8(frame + 12) != Some(internet_type[0])
        || arrived.read8(frame + 13) != Some(internet_type[1])
    {
        return None;
    }

    let mut packet = [0u8; 20 + 8 + 4 + 512];
    let available = (written - start) as usize;
    let length = if available < packet.len() {
        available
    } else {
        packet.len()
    };
    for (index, byte) in packet[..length].iter_mut().enumerate() {
        *byte = arrived.read8(start + index as u32)?;
    }

    let head = internet_header::read(&packet[..length]).ok()?;
    if head.protocol != 17 {
        return None;
    }
    let body = &packet[head.payload_at..head.payload_at + head.payload_bytes];
    // The sum the server computed, checked against the pseudo-header rebuilt
    // from the header that carried it. This is the first datagram whose sum
    // this kernel did not compute, over bytes it had not seen.
    let datagram = internet_udp::read(body, head.from, head.to, ours).ok()?;
    let message = &body[datagram.payload_at..datagram.payload_at + datagram.payload_bytes];
    let copied = if message.len() < into.len() {
        message.len()
    } else {
        into.len()
    };
    into[..copied].copy_from_slice(&message[..copied]);
    Some((datagram, copied))
}

/// Put one UDP datagram on the transmit queue and announce it.
///
/// The address exchange sends two datagrams that differ only in their
/// contents, so the layering -- Ethernet, IPv4, UDP, message -- is written
/// once here. Each layer's length is the one above it plus its own, and each
/// sum covers what is already written, so the order cannot be rearranged.
#[cfg(not(test))]
#[allow(clippy::too_many_arguments)]
fn send_datagram(
    report: &mut virtio_network_report,
    sending: &super::virtqueue::queue_layout,
    transmit_window: &device_window,
    region: &device_window,
    transmit_doorbell: u16,
    to_mac: [u8; 6],
    from: [u8; 4],
    to: [u8; 4],
    from_port: u16,
    to_port: u16,
    message: &[u8],
) -> Result<(), &'static str> {
    use super::dynamic_address::reply_bytes;
    use super::internet_header::{self, header_bytes as internet_bytes};
    use super::internet_udp::{self, datagram_header_bytes};
    use super::virtio_network_frame::{envelope, internet_type};
    use super::virtqueue_rings::republish;
    use crate::memory::physical::frame_size;

    let mut bytes = [0u8; 14 + 12 + 20 + 8 + reply_bytes];
    let whole = internet_bytes + datagram_header_bytes + message.len();
    let at = match envelope(&mut bytes, to_mac, report.mac, internet_type, whole) {
        Ok(at) => at,
        Err(_) => return Err("envelope_too_short"),
    };
    let datagram_length = match internet_udp::write(
        &mut bytes[at + internet_bytes..],
        from,
        to,
        from_port,
        to_port,
        message,
    ) {
        Ok(length) => length,
        Err(_) => return Err("datagram_too_short"),
    };
    // Protocol 17 is UDP, which the pseudo-header also carries: the two must
    // agree or a server computes a different sum and says nothing.
    if internet_header::write(&mut bytes[at..], from, to, 17, datagram_length, 1).is_err() {
        return Err("header_too_short");
    }
    let sent = at + internet_bytes + datagram_length;

    let Some(into) = device_window::new(report.frame_address, frame_size as u32) else {
        return Err("frame_unreachable");
    };
    for (index, byte) in bytes[..sent].iter().enumerate() {
        if !into.write8(index as u32, *byte) {
            return Err("frame_write_refused");
        }
    }
    if !transmit_window.write32(sending.descriptor_offset + 8, sent as u32) {
        return Err("descriptor_refused");
    }
    if let Err(error) = republish(sending, transmit_window, 0) {
        return Err(fill_named(error));
    }
    if let Err(error) = notify(region, transmit_doorbell, report.notify_multiplier, 1) {
        return Err(notify_named(error));
    }
    Ok(())
}

/// Read an arrived frame as an offer, if that is what it is.
///
/// Returns whether an offer for this interface was found. Everything that is
/// not one -- another protocol, another port, another host's offer -- is a
/// false rather than a refusal, because arriving is not a fault.
#[cfg(not(test))]
fn read_datagram(
    report: &mut virtio_network_report,
    descriptor: u16,
    written: u32,
    identity: u32,
    claiming: bool,
) -> bool {
    use super::dynamic_address::{client_port, read_acknowledgement, read_offer, reply_bytes};
    use super::internet_header;
    use super::internet_udp;
    use super::virtio_network_frame::{ethernet_header_bytes, header_bytes, internet_type};
    use crate::memory::physical::frame_size;

    let at = report.first_buffer_address + u64::from(descriptor) * frame_size;
    let start = (header_bytes + ethernet_header_bytes) as u32;
    if written <= start {
        return false;
    }
    let Some(arrived) = device_window::new(at, written) else {
        return false;
    };
    let frame = header_bytes as u32;
    if arrived.read8(frame + 12) != Some(internet_type[0])
        || arrived.read8(frame + 13) != Some(internet_type[1])
    {
        return false;
    }

    // Copy the packet out before reading it: the sums cover bytes that have to
    // be read more than once, and a window read per byte per pass is slower
    // than one pass into memory this kernel owns.
    let mut packet = [0u8; reply_bytes];
    let available = (written - start) as usize;
    let length = if available < packet.len() {
        available
    } else {
        packet.len()
    };
    for (index, byte) in packet[..length].iter_mut().enumerate() {
        match arrived.read8(start + index as u32) {
            Some(read) => *byte = read,
            None => return false,
        }
    }

    let Ok(head) = internet_header::read(&packet[..length]) else {
        return false;
    };
    if head.protocol != 17 {
        return false;
    }
    let body = &packet[head.payload_at..head.payload_at + head.payload_bytes];
    // The addresses come from the header that carried it, which is how a
    // receiver rebuilds the pseudo-header the sender summed.
    let Ok(datagram) = internet_udp::read(body, head.from, head.to, client_port) else {
        return false;
    };
    let message = &body[datagram.payload_at..datagram.payload_at + datagram.payload_bytes];
    if claiming {
        match read_acknowledgement(message, report.mac, identity, report.internet_address) {
            Ok(granted) => {
                // The address is this interface's only now. Reading it back
                // from the grant rather than keeping what was offered means a
                // server that granted something else cannot pass unnoticed:
                // `read_acknowledgement` refuses that outright.
                report.internet_address = granted.address;
                true
            }
            Err(_) => false,
        }
    } else {
        match read_offer(message, report.mac, identity) {
            Ok(offer) => {
                report.internet_address = offer.address;
                report.address_server = offer.server;
                report.address_server_named = offer.server_named;
                true
            }
            Err(_) => false,
        }
    }
}

/// Ask the gateway to echo a packet, and read what it sends back./// Ask the gateway to echo a packet, and read what it sends back.
///
/// This is the first thing this kernel says that is not about the segment it
/// is on. An ARP request asks a question only a neighbour can answer; an echo
/// request is addressed to a host, carried by IPv4, and a host that answers
/// one has parsed a header, checked two sums and routed a reply back.
///
/// The gateway's hardware address comes from the ARP reply read above, which
/// is the whole reason for having asked.
#[cfg(not(test))]
#[allow(clippy::too_many_arguments)]
fn echo(
    report: &mut virtio_network_report,
    receive_window: &device_window,
    receive: &super::virtqueue::queue_layout,
    sending: &super::virtqueue::queue_layout,
    transmit_window: &device_window,
    region: &device_window,
    transmit_doorbell: u16,
    already_received: u16,
) {
    use super::internet_echo::{asked, echo_named, packet_bytes, reply, request};
    use super::virtio_network_frame::{envelope, header_bytes, internet_type};
    use super::virtqueue_rings::republish;
    use crate::memory::physical::frame_size;

    const attempts: u32 = 2_000_000;
    /// The gateway a user-mode backend puts at the second address of its
    /// range. Not reachable off this machine.
    const there: [u8; 4] = [10, 0, 2, 2];

    if !report.gateway_known {
        report.echo_refusal = "gateway_unknown";
        return;
    }
    // Send from the address a server granted, not from a constant. Without
    // this the address exchange above is decorative, which is the same
    // objection that had the gateway's hardware address learned rather than
    // assumed.
    if !report.address_acknowledged {
        report.echo_refusal = "no_granted_address";
        return;
    }
    let here = report.internet_address;
    report.echo_from_granted = true;
    let ask = asked {
        identifier: 0x4558,
        sequence: 1,
    };
    report.echo_identifier = ask.identifier;
    report.echo_sequence = ask.sequence;

    // The frame: the device's header, an Ethernet header to the gateway, and
    // the packet. Written into the same buffer the ARP request used, which the
    // device has finished with.
    let Some(into) = device_window::new(report.frame_address, frame_size as u32) else {
        report.echo_refusal = "frame_unreachable";
        return;
    };
    let mut bytes = [0u8; header_bytes + 14 + packet_bytes];
    let at = match envelope(
        &mut bytes,
        report.gateway,
        report.mac,
        internet_type,
        packet_bytes,
    ) {
        Ok(at) => at,
        Err(_) => {
            report.echo_refusal = "envelope_too_short";
            return;
        }
    };
    if let Err(error) = request(&mut bytes[at..], here, there, ask) {
        report.echo_refusal = echo_named(error);
        return;
    }
    for (index, byte) in bytes.iter().enumerate() {
        if !into.write8(index as u32, *byte) {
            report.echo_refusal = "frame_write_refused";
            return;
        }
    }
    // The descriptor still names this buffer; only its length changes, because
    // the packet is longer than the ARP request was.
    let sent_bytes = (bytes.len() - header_bytes + header_bytes) as u32;
    if !transmit_window.write32(sending.descriptor_offset + 8, sent_bytes) {
        report.echo_refusal = "descriptor_refused";
        return;
    }
    if let Err(error) = republish(sending, transmit_window, 0) {
        report.echo_refusal = fill_named(error);
        return;
    }
    match notify(region, transmit_doorbell, report.notify_multiplier, 1) {
        Ok(_) => report.echo_sent = true,
        Err(error) => {
            report.echo_refusal = notify_named(error);
            return;
        }
    }

    // The answer. A gateway that answers has done rather more than a
    // neighbour answering an ARP request, so this is worth waiting for and
    // worth reading carefully.
    let mut waited = already_received;
    for _ in 0..attempts {
        report.echo_polls = report.echo_polls.wrapping_add(1);
        let Some(index) = published(receive, receive_window) else {
            report.echo_refusal = "receive_used_unreadable";
            return;
        };
        if index.wrapping_sub(waited) == 0 {
            core::hint::spin_loop();
            continue;
        }
        let done = match entry(
            receive,
            receive_window,
            waited % receive.size,
            report.buffer_length,
        ) {
            Ok(done) => done,
            Err(error) => {
                report.echo_refusal = used_named(error);
                return;
            }
        };
        waited = waited.wrapping_add(1);
        report.echo_bytes_returned = done.written;

        // Read the packet out of the buffer the device filled. Anything that
        // is not the answer -- another ARP request, a neighbour's traffic --
        // is passed over rather than refused: arriving at all is not a fault.
        let at = report.first_buffer_address + u64::from(done.descriptor) * frame_size;
        let mut packet = [0u8; packet_bytes];
        let read = read_packet(at, done.written, &mut packet);
        let _ = republish(receive, receive_window, done.descriptor);
        let _ = notify(region, report.notify_offset, report.notify_multiplier, 0);
        if !read {
            continue;
        }
        match reply(&packet, ask) {
            Ok(answer) => {
                report.echo_identifier = answer.identifier;
                report.echo_sequence = answer.sequence;
                report.echo_payload_intact = answer.payload_intact;
                report.echo_answered = true;
                return;
            }
            // Not an answer to this question. Keep waiting rather than
            // refusing: a segment carries other people's packets.
            Err(_) => continue,
        }
    }
    report.echo_refusal = "never_answered";
}

/// Copy an arrived IPv4 packet out of the buffer the device filled.
///
/// Returns whether the frame carried IPv4 and was long enough to hold a
/// packet. The Ethernet header is skipped, and the device's own header before
/// it, neither of which the internet layer knows about.
#[cfg(not(test))]
fn read_packet(at: u64, written: u32, into: &mut [u8]) -> bool {
    use super::virtio_network_frame::{ethernet_header_bytes, header_bytes, internet_type};

    let start = (header_bytes + ethernet_header_bytes) as u32;
    if written < start {
        return false;
    }
    let Some(arrived) = device_window::new(at, written) else {
        return false;
    };
    let frame = header_bytes as u32;
    // Only IPv4 frames hold a packet this can read.
    if arrived.read8(frame + 12) != Some(internet_type[0])
        || arrived.read8(frame + 13) != Some(internet_type[1])
    {
        return false;
    }
    for (index, byte) in into.iter_mut().enumerate() {
        let offset = start + index as u32;
        if offset >= written {
            // Shorter than a whole packet: what was read is left in place and
            // the sums will refuse it, which is the right answer for a frame
            // that does not hold what it claims.
            return index > 0;
        }
        match arrived.read8(offset) {
            Some(read) => *byte = read,
            None => return false,
        }
    }
    true
}

/// A queue's notification offset, read with that queue selected.
#[cfg(not(test))]
fn doorbell_of(configuration: &mut mapped_common, index: u16) -> Option<u16> {
    if !configuration.window.write16(queue_select, index) {
        return None;
    }
    configuration.window.read16(queue_notify_off)
}

/// Read a used index until it passes `already`, counting every read.
///
/// Returns the index once it has moved, or nothing if the attempts ran out.
/// The comparison is a wrapping difference, so an index that has wrapped past
/// sixty-five thousand entries still reads as having moved on.
#[cfg(not(test))]
fn wait_past(
    laid: &super::virtqueue::queue_layout,
    window: &device_window,
    already: u16,
    attempts: u32,
    report: &mut virtio_network_report,
) -> Option<u16> {
    for _ in 0..attempts {
        report.transmit_polls = report.transmit_polls.wrapping_add(1);
        let index = published(laid, window)?;
        if index.wrapping_sub(already) > 0 {
            return Some(index);
        }
        core::hint::spin_loop();
    }
    None
}

/// Read the frame the device wrote, from the buffer it said it wrote into.
///
/// Everything here was chosen by whatever is on the other end of the segment,
/// so it is read into the record and not acted on. The frame begins with the
/// device's own header, whose length is fixed by the features agreed, and the
/// Ethernet frame follows it.
#[cfg(not(test))]
fn read_arrival(report: &mut virtio_network_report, descriptor: u16, written: u32) {
    use super::virtio_network_frame::{ethernet_header_bytes, header_bytes};
    use crate::memory::physical::frame_size;

    // The device names a descriptor, and each descriptor is one frame, so the
    // buffer's address follows from the base rather than being taken on trust.
    let at = report.first_buffer_address + u64::from(descriptor) * frame_size;
    // Too short to hold a header and an Ethernet frame is too short to read.
    if written < (header_bytes + ethernet_header_bytes) as u32 {
        report.receive_used_refusal = "arrival_too_short";
        return;
    }
    let Some(arrived) = device_window::new(at, written) else {
        report.receive_used_refusal = "arrival_unreachable";
        return;
    };
    let frame = header_bytes as u32;

    // Addressed to this interface, by the address the device published for
    // it. A frame addressed elsewhere is one this kernel should not have been
    // given, which is worth knowing even though nothing acts on it.
    let mut ours = true;
    for (index, byte) in report.mac.iter().enumerate() {
        if arrived.read8(frame + index as u32) != Some(*byte) {
            ours = false;
        }
    }
    report.receive_addressed_to_us = ours;

    if let (Some(high), Some(low)) = (arrived.read8(frame + 12), arrived.read8(frame + 13)) {
        report.receive_ethertype = u16::from(high) << 8 | u16::from(low);
    }
    // ARP's operation, which says whether this is a question or an answer.
    if report.receive_ethertype == 0x0806
        && let (Some(high), Some(low)) = (arrived.read8(frame + 20), arrived.read8(frame + 21))
    {
        report.receive_arp_operation = u16::from(high) << 8 | u16::from(low);
        // An ARP reply names the sender's hardware address, which is the
        // whole reason for asking: it is the address a packet to that host
        // has to be sent to. Taking it from the ARP body rather than from the
        // Ethernet header is what the protocol intends, and the two can
        // legitimately differ when something answers on another's behalf.
        if report.receive_arp_operation == 2 {
            let mut learned = [0u8; 6];
            let mut whole = true;
            for (index, byte) in learned.iter_mut().enumerate() {
                match arrived.read8(frame + 22 + index as u32) {
                    Some(read) => *byte = read,
                    None => whole = false,
                }
            }
            if whole && learned != [0; 6] && learned != [0xff; 6] {
                report.gateway = learned;
                report.gateway_known = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::virtio_network::{placement, prepared};
    use super::*;

    /// A common configuration structure in host memory, so the offsets this
    /// module hard-codes are checked against the layout the specification
    /// fixes rather than taken on trust.
    #[test]
    fn the_common_configuration_offsets_match_the_specification() {
        let mut backing = [0u32; 16];
        let mut configuration = mapped_common {
            window: device_window::over(&mut backing, handshake_bytes),
        };
        // Status is one byte at 0x14, so it must not disturb its neighbours.
        configuration.set_status(0x07);
        assert_eq!(configuration.status(), 0x07);
        assert_eq!(backing[5] & 0x0000_00ff, 0x07, "status is not at 0x14");
        assert_eq!(backing[4], 0, "writing status disturbed 0x10");

        // A feature read selects a half and then reads the data register.
        backing[1] = 0xaaaa_5555;
        assert_eq!(configuration.device_features(1), 0xaaaa_5555);
        assert_eq!(backing[0], 1, "the select register is not at 0x00");

        // A feature write selects a half and then writes the data register.
        configuration.set_driver_features(1, 0x1234_5678);
        assert_eq!(backing[2], 1, "the driver select register is not at 0x08");
        assert_eq!(
            backing[3], 0x1234_5678,
            "the driver data register is not at 0x0c"
        );
    }

    #[test]
    fn a_refused_access_reports_the_device_as_failed_rather_than_inventing_one() {
        // A window too small to hold the status byte at all.
        let mut backing = [0u32; 16];
        let mut configuration = mapped_common {
            window: device_window::over(&mut backing, 4),
        };
        assert_eq!(
            configuration.status() & 0x80,
            0x80,
            "a status that could not be read was reported as a working device"
        );
        assert_eq!(
            configuration.device_features(0),
            0,
            "a feature set that could not be read was reported as offered"
        );
    }

    #[test]
    fn every_handshake_refusal_has_a_distinct_name() {
        let all = [
            handshake_named(virtio_error::reset_refused),
            handshake_named(virtio_error::version_absent),
            handshake_named(virtio_error::required_feature_absent),
            handshake_named(virtio_error::features_refused),
            handshake_named(virtio_error::reset_requested),
            handshake_named(virtio_error::device_failed),
        ];
        for (index, left) in all.iter().enumerate() {
            assert!(!left.is_empty());
            for right in all.iter().skip(index + 1) {
                assert_ne!(left, right, "two handshake refusals share a name");
            }
        }
    }

    #[test]
    fn a_prepared_function_is_reported_whole() {
        let report = reported(Ok(prepared {
            address: 0x8000_2000,
            common: placement {
                base: 0x1_0000_0000,
                length: 0x1000,
            },
            notify: placement {
                base: 0x1_0000_3000,
                length: 0x1000,
            },
            notify_multiplier: 4,
            device: Some(placement {
                base: 0x1_0000_4000,
                length: 0x20,
            }),
        }));
        assert!(report.found);
        assert_eq!(report.refusal, "");
        assert_eq!(report.refused_structure, "");
        assert_eq!(report.address, 0x8000_2000);
        assert_eq!(report.common_base, 0x1_0000_0000);
        assert_eq!(report.notify_base, 0x1_0000_3000);
        assert_eq!(report.notify_multiplier, 4);
    }

    #[test]
    fn every_refusal_has_a_reason_and_leaves_no_address_behind() {
        for error in [
            prepare_error::absent,
            prepare_error::ambiguous,
            prepare_error::unstable,
            prepare_error::structure_absent(structure_kind::notify),
            prepare_error::structure_ambiguous(structure_kind::common),
            prepare_error::region_absent(structure_kind::common),
            prepare_error::region_not_memory(structure_kind::common),
            prepare_error::outside_region(structure_kind::notify),
        ] {
            let report = reported(Err(error));
            assert!(!report.found, "{error:?} reported as found");
            assert!(!report.refusal.is_empty(), "{error:?} has no reason");
            // A refusal that still carried an address would invite a caller to
            // use one that was never checked.
            assert_eq!(report.address, 0, "{error:?} kept an address");
            assert_eq!(report.common_base, 0, "{error:?} kept a common base");
            assert_eq!(report.notify_base, 0, "{error:?} kept a notify base");
            assert_eq!(report.notify_multiplier, 0, "{error:?} kept a multiplier");
        }
    }

    #[test]
    fn a_refusal_naming_a_structure_says_which_one() {
        assert_eq!(
            refused(prepare_error::outside_region(structure_kind::notify)),
            ("outside_region", "notify")
        );
        assert_eq!(
            refused(prepare_error::region_not_memory(structure_kind::common)),
            ("region_not_memory", "common")
        );
        // A refusal about the device as a whole names no structure.
        assert_eq!(refused(prepare_error::absent), ("absent", ""));
        assert_eq!(refused(prepare_error::unstable), ("unstable", ""));
    }

    #[test]
    fn the_reasons_are_distinct_so_a_log_line_identifies_one_cause() {
        let all = [
            refused(prepare_error::absent),
            refused(prepare_error::ambiguous),
            refused(prepare_error::unstable),
            refused(prepare_error::structure_absent(structure_kind::common)),
            refused(prepare_error::structure_ambiguous(structure_kind::common)),
            refused(prepare_error::region_absent(structure_kind::common)),
            refused(prepare_error::region_not_memory(structure_kind::common)),
            refused(prepare_error::outside_region(structure_kind::common)),
        ];
        for (index, left) in all.iter().enumerate() {
            for right in all.iter().skip(index + 1) {
                assert_ne!(left, right, "two refusals share a reason");
            }
        }
    }

    #[test]
    fn every_structure_kind_has_a_name() {
        for kind in [
            structure_kind::common,
            structure_kind::notify,
            structure_kind::interrupt_status,
            structure_kind::device,
            structure_kind::configuration_access,
            structure_kind::shared_memory,
        ] {
            assert!(!named(kind).is_empty(), "{kind:?} has no name");
        }
    }
}
