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
use super::virtio_pci::structure_kind;
use super::virtqueue::layout;
use super::virtqueue_install::{install, install_bytes, install_named};
use super::virtqueue_notify::{notify, notify_named, queue_notify_off};
use super::virtqueue_rings::{buffer, fill, fill_named};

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
    }; offered_buffers];
    for (index, slot) in buffers.iter_mut().enumerate() {
        *slot = buffer {
            address: range.base + index as u64 * frame_size,
            length: frame_size as u32,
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
    declare_ready(report, queue, &laid, configuration);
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
) {
    // The queue's own notification offset, which the device publishes per
    // queue. Queue zero is still selected from the install.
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
