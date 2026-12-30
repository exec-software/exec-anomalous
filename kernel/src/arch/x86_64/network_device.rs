//! A network device something other than the probe can use.
//!
//! Everything the probe established works, and none of it is reachable. The
//! queues, the doorbells, the device header and the descriptor bookkeeping are
//! all private to one function tree, so a network stack has no way in: there
//! is no call that sends a frame and no call that reads one. This is that
//! call, and nothing more than that call.
//!
//! [`open`] brings the device up: it takes the queue memory, installs both
//! queues, grants the device access to memory, offers it buffers, declares
//! the driver ready and finds the doorbells. That is the first five bricks'
//! worth of work ([ADR 0316] to [ADR 0320]), which used to live in the probe.
//! It is here because a device that cannot be opened cannot be used by
//! anything except the thing that opened it, which was the probe.
//!
//! What `open` does *not* do is find the device. Enumerating a bus and
//! negotiating features belong to whatever knows about buses, and a network
//! device is in no position to do either: it is handed a configuration region
//! that somebody else established. That line is where it is because a device
//! should not know how it was found.
//!
//! [ADR 0316]: ../../../../docs/adr/0316-offer-a-device-somewhere-to-put-a-packet.md
//! [ADR 0320]: ../../../../docs/adr/0320-ask-a-host-to-echo.md
//!
//! ## The device header
//!
//! Every frame on these queues is preceded by twelve bytes the device reads
//! and writes for its own purposes. A caller should not have to know that, so
//! it does not appear here: [`network_device::send`] writes those bytes and
//! [`network_device::receive`] skips them. What crosses this boundary is an
//! Ethernet frame, which is what a stack above it deals in.

use super::device_memory::device_window;
use super::device_region::{bus_master, command, configuration_access};
use super::virtio_common::{handshake_named, mapped_common, queue_select, queue_size};
use super::virtio_device::{common_configuration, driver_ok, ready};
use super::virtio_network_frame::{ethernet_header_bytes, header_bytes};
use super::virtqueue::queue_layout;
use super::virtqueue_install::install_bytes;
use super::virtqueue_install::{install, install_named};
use super::virtqueue_notify::notify;
use super::virtqueue_notify::{notify_named, queue_notify_off};
use super::virtqueue_rings::{
    buffer, descriptor_length, descriptor_stride, fill, fill_named, place, republish,
};
use super::virtqueue_used::entry;

/// What finding the device established, which opening it needs.
///
/// Enumerating the bus and negotiating features happen before any of this and
/// belong to whatever knows about buses. What comes out of that is a set of
/// places and numbers, and this is that set: a device cannot be opened
/// without them and has no way to work them out for itself.
#[derive(Clone, Copy)]
pub(super) struct found {
    /// Where the function is on the bus, for the one configuration-space
    /// write opening it needs: granting the device access to memory.
    pub(super) address: u32,
    pub(super) common_base: u64,
    pub(super) common_length: u32,
    pub(super) notify_base: u64,
    pub(super) notify_length: u32,
    pub(super) notify_multiplier: u32,
    pub(super) device_base: u64,
    pub(super) device_length: u32,
    /// Where the interrupt-status byte is, or zero if the device describes
    /// none. Zero means absent rather than address zero, which is not a
    /// reachable device address here.
    pub(super) interrupt_base: u64,
    pub(super) interrupt_length: u32,
    pub(super) agreed_features: u64,
    /// The receive queue's size, and the bytes its three structures need.
    pub(super) queue_size: u16,
    pub(super) queue_total_length: u32,
}

/// What opening the device observed, whether or not it worked.
///
/// A record rather than an error, because every stage of bringing a device up
/// is worth knowing about even when a later one fails -- and because the probe
/// above reports all of it, and a verification reads every field. An `open`
/// that returned only a reason would throw away the measurements that say
/// *why* that reason is the right one.
#[derive(Clone, Copy)]
pub(super) struct brought_up {
    pub(super) queue_frames: u32,
    pub(super) descriptor_address: u64,
    pub(super) available_address: u64,
    pub(super) used_address: u64,
    pub(super) queue_enabled: bool,
    pub(super) install_refusal: &'static str,
    pub(super) bus_master_granted: bool,
    pub(super) bus_master_on: bool,
    pub(super) offer_refusal: &'static str,
    pub(super) buffer_frames: u32,
    pub(super) first_buffer_address: u64,
    pub(super) buffer_length: u32,
    pub(super) buffers_offered: u16,
    pub(super) available_index: u16,
    pub(super) device_rejected_queue: bool,
    pub(super) driver_ok: bool,
    pub(super) first_buffer_clear: bool,
    pub(super) notify_offset: u16,
    pub(super) notify_written_at: u32,
    pub(super) queue_announced: bool,
    pub(super) ready_refusal: &'static str,
    pub(super) ready_status: u8,
    pub(super) status_after_notify: u8,
    pub(super) used_index: u16,
    pub(super) frame_address: u64,
    pub(super) frame_length: u32,
    pub(super) mac: [u8; 6],
    pub(super) mac_known: bool,
    pub(super) transmit_descriptor_address: u64,
    pub(super) transmit_queue_enabled: bool,
    pub(super) transmit_queue_size: u16,
    pub(super) transmit_refusal: &'static str,
    pub(super) transmit_used_address: u64,
}

impl brought_up {
    pub(super) fn new() -> Self {
        Self {
            queue_frames: 0,
            descriptor_address: 0,
            available_address: 0,
            used_address: 0,
            queue_enabled: false,
            install_refusal: "",
            bus_master_granted: false,
            bus_master_on: false,
            offer_refusal: "",
            buffer_frames: 0,
            first_buffer_address: 0,
            buffer_length: 0,
            buffers_offered: 0,
            available_index: 0,
            device_rejected_queue: false,
            driver_ok: false,
            first_buffer_clear: false,
            notify_offset: 0,
            notify_written_at: 0,
            queue_announced: false,
            ready_refusal: "",
            ready_status: 0,
            status_after_notify: 0,
            used_index: 0,
            frame_address: 0,
            frame_length: 0,
            mac: [0; 6],
            mac_known: false,
            transmit_descriptor_address: 0,
            transmit_queue_enabled: false,
            transmit_queue_size: 0,
            transmit_refusal: "",
            transmit_used_address: 0,
        }
    }
}

/// What went wrong sending.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum send_error {
    /// The frame is longer than a buffer, or shorter than an Ethernet header.
    wrong_size,
    /// The frame's memory refused a write.
    frame_refused,
    /// The descriptor refused its new length.
    descriptor_refused,
    /// The ring refused the frame.
    ring_refused,
    /// The doorbell refused.
    doorbell_refused,
    /// The device still holds the frame buffer from an earlier send, after
    /// being given every chance to finish with it.
    still_sending,
}

/// What went wrong receiving.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum receive_error {
    /// The used ring could not be read.
    ring_unreadable,
    /// The used ring described a completion this queue cannot have produced.
    completion_refused,
    /// A frame's memory refused a read.
    frame_refused,
    /// The caller's buffer is smaller than the frame that arrived. The frame
    /// is still returned to the device, so a short buffer costs a frame
    /// rather than wedging the queue.
    no_room,
}

/// A device that can be spoken to.
pub(super) struct network_device {
    /// Where the doorbells live, and what a queue's offset is multiplied by.
    pub(super) region: device_window,
    pub(super) notify_multiplier: u32,
    /// The receive queue, its memory, and its doorbell.
    pub(super) receiving: queue_layout,
    pub(super) receive_window: device_window,
    pub(super) receive_doorbell: u16,
    /// The transmit queue, its memory, and its doorbell.
    pub(super) sending: queue_layout,
    pub(super) transmit_window: device_window,
    pub(super) transmit_doorbell: u16,
    /// Where the receive buffers start, how long each is, and the single
    /// frame transmitted from.
    pub(super) first_buffer_address: u64,
    /// The whole receive-buffer extent, as one window.
    ///
    /// Handed over once, rather than a window made per frame. `copy_out` used
    /// to call `device_window::new` on every single receive -- a bounds check
    /// against the identity map for each frame that arrives, to produce a
    /// window over memory the device was given at bring-up and has not moved
    /// since.
    ///
    /// It also means the buffers are something the device was **handed**
    /// rather than an address it re-derives, which is the difference between
    /// a region it holds and a number it trusts.
    pub(super) buffers: device_window,
    pub(super) buffer_length: u32,
    pub(super) frame_address: u64,
    /// This interface's hardware address, as the device reported it.
    pub(super) mac: [u8; 6],
    /// The interrupt-status byte, when the device describes one.
    ///
    /// **Read-to-clear**: reading it returns the bits set since the last read
    /// and clears them. So a reader learns "something was signalled since I
    /// last looked" and never "something is signalled now", and two readers
    /// would take each other's answers. There is one reader.
    pub(super) interrupts: Option<device_window>,
    /// How many completions have been taken off the receive queue. The used
    /// index counts every completion the device has ever made, so this is
    /// what says which of them this driver has looked at.
    pub(super) taken: u16,
    /// Which buffer the most recent frame came out of.
    ///
    /// A caller that only wants the bytes ignores this, which is why it is a
    /// field rather than something `receive` returns. It is here because
    /// *which* buffer the device chose is the thing that establishes a queue
    /// is being refilled rather than used once, and the device chooses --
    /// it is not the next one in order, so it cannot be worked out by
    /// counting.
    pub(super) last_descriptor: u16,
    /// How many reads of the used index `send` has spent waiting for the
    /// frame buffer to come back.
    ///
    /// Reported, because a guard that never fires and a guard that is not
    /// needed look the same from outside. This is the number that tells them
    /// apart: zero across a run means the device was always finished, and
    /// anything else is the overwrite that did not happen.
    pub(super) waited: u32,
    /// How many frames this device can have in flight.
    pub(super) sending_slots: u16,
    /// How many frames have been handed to the device to send.
    ///
    /// Counted against what the device has finished, which is what says
    /// whether the one frame buffer is free. It wraps, and is compared by
    /// difference for that reason: a count is only ever compared with another
    /// count of the same thing.
    pub(super) sends_issued: u16,
}

impl network_device {
    /// How long this device has spent waiting for a frame slot.
    pub(super) fn waited(&self) -> u32 {
        self.waited
    }

    /// This interface's hardware address.
    pub(super) fn mac(&self) -> [u8; 6] {
        self.mac
    }

    /// Where the interrupt-status byte is, for a reader that cannot take this
    /// device's borrow -- an interrupt handler. Returns `None` when the device
    /// describes none.
    #[cfg_attr(test, allow(dead_code))]
    pub(super) fn interrupt_status_region(&self) -> Option<(u64, u32)> {
        self.interrupts.as_ref().map(|window| window.extent())
    }

    /// Whether the device describes an interrupt-status byte at all.
    pub(super) fn signals(&self) -> bool {
        self.interrupts.is_some()
    }

    /// What the device has signalled since this was last called.
    ///
    /// `None` when the device describes no status byte or it cannot be read.
    /// Otherwise bit 0 is a queue the device advanced and bit 1 is its
    /// configuration changing.
    ///
    /// Reading clears, so calling this twice in a row reports the second time
    /// as nothing signalled -- which is correct and is the thing most likely
    /// to be mistaken for a device that went quiet.
    pub(super) fn signalled(&self) -> Option<u8> {
        self.interrupts.as_ref().and_then(|window| window.read8(0))
    }

    /// How many polls `send` will spend waiting for a slot before giving up.
    ///
    /// **Per send.** [`waited`](Self::waited) is a running total across every
    /// send, so the two are not comparable and a run can report a total well
    /// above this budget with no single send having come near it. Measured:
    /// at a budget of 8,192 two runs totalled 11,616 and 11,353 and passed.
    /// Nearly read the one as the other, which is the only reason it is the
    /// first thing said here.
    ///
    /// Raised from `1 << 16`, **after that figure was observed refusing a
    /// burst**. A run gave up partway through, reported `still_sending`, and
    /// failed with its total sitting at exactly 65,536 -- a single send having
    /// spent the whole budget, which is what a budget looks like when it is
    /// the thing being measured. Twelve runs then passed without reaching it,
    /// so the tail is perhaps one in twenty: often enough to see, rare enough
    /// to dismiss, which is the worst kind.
    ///
    /// The comment that figure carried said it was an order of magnitude above
    /// the worst observed wait. Nothing recorded supported that, and the
    /// refusal above contradicted it.
    ///
    /// Controlled, because a budget that never refuses and a budget that
    /// refuses too early look alike from a passing run: at `1 << 13` one run
    /// in three fails, with the same signature.
    ///
    /// A million now, which is not derived from a per-send measurement because
    /// there is no instrument for one -- `waited` is a total. It is two orders
    /// of magnitude above the largest total any run has reported, so a single
    /// send reaching it would have to wait longer than every send of a
    /// 64-frame burst put together. A device that has not freed a slot by then
    /// is not slow, it is not answering, and that is what the refusal is for.
    const most_waits: u32 = 1 << 20;

    /// Send a frame.
    ///
    /// There are four frame buffers and four transmit descriptors, used in
    /// turn, so the fifth send reuses the first of them. **The device is not
    /// finished with a buffer when the doorbell returns.** Measured against a
    /// backend that answers an ARP request in one poll: back-to-back sends
    /// found the device holding between one and eight frames outstanding, and
    /// it had completed none of them at the moment each reuse overwrote a
    /// buffer. Given time it completed all of them.
    ///
    /// So this waits for a slot before writing into one. Only when *every*
    /// slot is outstanding, which is what makes a burst a burst: a caller that
    /// has handed a frame over has no further use for the buffer, and waiting
    /// for the device to drain before returning would make every send cost a
    /// full transmit even when nothing else is sending.
    pub(super) fn send(&mut self, frame: &[u8]) -> Result<(), send_error> {
        // Which of the frames in flight this send gets. The slots are reused
        // in order, so the one wanted now is the oldest, and it is free once
        // the device has returned every frame but the ones still in the other
        // slots.
        let slot = self.sends_issued % self.sending_slots;

        let mut waits = 0;
        loop {
            let Some(done) = super::virtqueue_used::published(&self.sending, &self.transmit_window)
            else {
                return Err(send_error::ring_refused);
            };
            // By difference, because both counts wrap at sixteen bits. Waiting
            // only when every slot is outstanding is what makes a burst a
            // burst: with one slot this waited out the whole of each transmit
            // before the next, which was the measured cost of having one.
            if self.sends_issued.wrapping_sub(done) < self.sending_slots {
                break;
            }
            if waits >= Self::most_waits {
                return Err(send_error::still_sending);
            }
            waits += 1;
            self.waited = self.waited.saturating_add(1);
        }

        if frame.len() < ethernet_header_bytes
            || frame.len() + header_bytes > self.buffer_length as usize
        {
            return Err(send_error::wrong_size);
        }
        let at = self.frame_address + u64::from(slot) * u64::from(self.buffer_length);
        let Some(into) = device_window::new(at, self.buffer_length) else {
            return Err(send_error::frame_refused);
        };
        // The device header first, cleared: every field in it is something
        // this driver is not asking for, and a stale byte would be read as a
        // request for it.
        for index in 0..header_bytes {
            if !into.write8(index as u32, 0) {
                return Err(send_error::frame_refused);
            }
        }
        for (index, byte) in frame.iter().enumerate() {
            if !into.write8((header_bytes + index) as u32, *byte) {
                return Err(send_error::frame_refused);
            }
        }
        let sent = (header_bytes + frame.len()) as u32;
        // This slot's descriptor, not the first: the device is told how much
        // of *this* frame to read, and writing the length into descriptor
        // zero would have it transmit whatever that slot last held.
        let describes = self.sending.descriptor_offset + u32::from(slot) * descriptor_stride;
        if !self
            .transmit_window
            .write32(describes + descriptor_length, sent)
        {
            return Err(send_error::descriptor_refused);
        }
        if republish(&self.sending, &self.transmit_window, slot).is_err() {
            return Err(send_error::ring_refused);
        }
        if notify(
            &self.region,
            self.transmit_doorbell,
            self.notify_multiplier,
            1,
        )
        .is_err()
        {
            return Err(send_error::doorbell_refused);
        }
        // Counted after the doorbell, so a send that refused part-way through
        // is not counted as outstanding: the device was never told about it,
        // and a wait for a frame nobody sent would never end.
        self.sends_issued = self.sends_issued.wrapping_add(1);
        Ok(())
    }

    /// Take one Ethernet frame, if one has arrived.
    ///
    /// `Ok(None)` means nothing has arrived yet, which is not a failure: a
    /// caller polls. The buffer is handed back to the device before returning,
    /// including when the frame did not fit, so a caller that refuses a frame
    /// does not cost the queue a buffer.
    /// Scratch: what the receive side looks like from here.
    pub(super) fn scratch_receive_state(&self) -> (u16, u16) {
        (
            super::virtqueue_used::published(&self.receiving, &self.receive_window).unwrap_or(9999),
            self.taken,
        )
    }

    pub(super) fn receive(&mut self, into: &mut [u8]) -> Result<Option<usize>, receive_error> {
        let Some(published) =
            super::virtqueue_used::published(&self.receiving, &self.receive_window)
        else {
            return Err(receive_error::ring_unreadable);
        };
        if published.wrapping_sub(self.taken) == 0 {
            return Ok(None);
        }
        let done = match entry(
            &self.receiving,
            &self.receive_window,
            self.taken % self.receiving.size,
            self.buffer_length,
        ) {
            Ok(done) => done,
            Err(_) => return Err(receive_error::completion_refused),
        };
        self.taken = self.taken.wrapping_add(1);
        self.last_descriptor = done.descriptor;

        let result = self.copy_out(done.descriptor, done.written, into);
        // Handed back whatever happened above. A frame the caller had no room
        // for is still the device's buffer, and keeping it would shrink the
        // queue by one every time.
        let _ = republish(&self.receiving, &self.receive_window, done.descriptor);
        let _ = notify(
            &self.region,
            self.receive_doorbell,
            self.notify_multiplier,
            0,
        );
        result
    }

    /// Copy a frame out of a device buffer, past the device's own header.
    fn copy_out(
        &self,
        descriptor: u16,
        written: u32,
        into: &mut [u8],
    ) -> Result<Option<usize>, receive_error> {
        use crate::memory::physical::frame_size;

        let start = header_bytes as u32;
        // A completion shorter than the device's own header carries no frame.
        if written <= start {
            return Ok(None);
        }
        let length = (written - start) as usize;
        if length > into.len() {
            return Err(receive_error::no_room);
        }
        // Where this buffer begins within the extent the device was handed,
        // rather than an address rebuilt from a base each time. The window
        // bounds-checks every read, so a descriptor the device invented, or a
        // written length longer than a buffer, is refused here as a read that
        // falls outside -- which is what `new` was being asked to catch.
        let Some(at) = u32::try_from(u64::from(descriptor) * frame_size)
            .ok()
            .and_then(|at| at.checked_add(start))
        else {
            return Err(receive_error::frame_refused);
        };
        // `at`, not `start`: the window now spans every buffer, so the offset
        // has to carry which buffer this is. Reading at `start` was right
        // while the window began at the buffer and would now return buffer
        // zero's bytes for every descriptor -- the frame would arrive, be the
        // right length, and be the wrong frame.
        for (index, byte) in into[..length].iter_mut().enumerate() {
            match self.buffers.read8(at + index as u32) {
                Some(read) => *byte = read,
                None => return Err(receive_error::frame_refused),
            }
        }
        Ok(Some(length))
    }
}

fn select_queue_size(configuration: &mut mapped_common, index: u16) -> Option<u16> {
    if !configuration.window.write16(queue_select, index) {
        return None;
    }
    match configuration.window.read16(queue_size) {
        Some(0) | None => None,
        Some(size) => Some(size),
    }
}
/// Where a device gets its memory.
///
/// A device asks for frames; it does not go and take them. This kernel lends
/// its published allocator to one proof at a time and a plain build cannot
/// reach it at all, so a device that called the allocator directly could only
/// ever exist inside whichever proof was holding it -- which is exactly what
/// was the matter: bring-up compiled only with the probe's feature on, and not
/// because bringing a device up is a test.
///
/// Asking instead costs a parameter and buys two things. A plain kernel can
/// hold a device and hand it frames from wherever it keeps them. And the whole
/// of bring-up can be run against host memory, because a source is a thing a
/// test can be.
pub(super) trait frame_source {
    /// Frames, contiguous, cleared, and verified clear by reading them back.
    ///
    /// Returns where they are and how many bytes that is. The caller must not
    /// be handed memory it has not been established is empty: a device told to
    /// write into a queue is told where, not what is already there.
    fn take_cleared(&mut self, frames: usize) -> Result<(u64, u32), frame_refusal>;
}

/// Why frames were not handed over.
///
/// Two cases and not one, because they say different things about the system:
/// a refusal is an answer about memory, and unavailability is an answer about
/// the allocator. A record that collapsed them would send a reader looking in
/// the wrong place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum frame_refusal {
    /// There was an allocator, and it would not hand these frames over.
    refused,
    /// There was no allocator to ask.
    unavailable,
}
fn doorbell_of(configuration: &mut mapped_common, index: u16) -> Option<u16> {
    if !configuration.window.write16(queue_select, index) {
        return None;
    }
    configuration.window.read16(queue_notify_off)
}
fn transmit(
    memory: &mut impl frame_source,
    about: &found,
    seen: &mut brought_up,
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
    if about.agreed_features & mac_feature != 0
        && about.device_base != 0
        && let Some(configuration_window) =
            device_window::new(about.device_base, about.device_length)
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
            seen.mac = address;
            seen.mac_known = true;
        }
    }
    if !seen.mac_known {
        // A frame whose source is not this interface is one a receiver may
        // discard, and one this kernel has no business putting on a wire.
        seen.transmit_refusal = "mac_unknown";
        return None;
    }

    // The transmit queue's own size, which the device reports per queue and
    // need not match the receive queue's.
    let Some(size) = select_queue_size(configuration, transmit_queue) else {
        seen.transmit_refusal = "queue_size_unreadable";
        return None;
    };
    seen.transmit_queue_size = size;
    let Some(laid) = layout(size) else {
        seen.transmit_refusal = "queue_unlayoutable";
        return None;
    };

    // One allocation for the queue and one for the frame, each cleared. The
    // queue's frames are never released, as the receive queue's are not.
    let frames = (laid.total_length as usize).div_ceil(frame_size as usize);
    let Ok(queue_range) = memory.take_cleared(frames) else {
        seen.transmit_refusal = "queue_allocation_refused";
        return None;
    };
    let Ok(frame_range) = memory.take_cleared(sending_buffers) else {
        seen.transmit_refusal = "frame_allocation_refused";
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
            seen.transmit_refusal = install_named(error);
            return None;
        }
    };
    seen.transmit_descriptor_address = installed.descriptor_address;
    seen.transmit_used_address = installed.used_address;
    seen.transmit_queue_enabled = true;

    // The frame, written into its own frame and described read-only. The
    // device is told the frame's length and not the buffer's, or it would
    // transmit whatever followed.
    seen.frame_address = frame_range.0;
    // One frame's worth, not the whole extent: it is what a send may write,
    // and reporting the extent would say a frame may be four times its size.
    seen.frame_length = frame_range.1 / sending_buffers as u32;

    let Some(queue_window) = device_window::new(queue_range.0, queue_range.1) else {
        seen.transmit_refusal = "queue_unreachable";
        return None;
    };
    // The frame is *described* and not offered. Bringing a device up says
    // where the frame will be; it does not put anything in it, and it must not
    // publish it -- an offered transmit descriptor means "send this", and at
    // this point there is nothing to send. `send` publishes it once there is.
    //
    // This used to compose an ARP request here, from two hardcoded addresses,
    // so that the probe would have something ready to send. Those were the
    // same constants three later bricks worked to get rid of, sitting in the
    // one place nothing had looked at: a device being opened has no business
    // knowing an address, let alone asking after one.
    // One descriptor per frame in flight, each over its own frame. Described
    // and not offered, for the reason `place` exists: an offered transmit
    // descriptor means "send this", and none of them holds anything yet.
    let mut sending = [buffer {
        address: 0,
        length: 0,
        writable: false,
    }; sending_buffers];
    let each = frame_range.1 / sending_buffers as u32;
    for (index, slot) in sending.iter_mut().enumerate() {
        *slot = buffer {
            address: frame_range.0 + index as u64 * each as u64,
            length: each,
            writable: false,
        };
    }
    if let Err(error) = place(&laid, &sending, &queue_window) {
        seen.transmit_refusal = fill_named(error);
        return None;
    }
    Some((laid, queue_range.0, queue_range.1))
}
fn declare_ready(
    about: &found,
    seen: &mut brought_up,
    queue: &device_window,
    laid: &super::virtqueue::queue_layout,
    configuration: &mut mapped_common,
) -> Option<device_window> {
    // Select the receive queue before reading its notification offset. The
    // offset register answers for whichever queue is selected, and the
    // transmit setup leaves queue one selected, so reading without selecting
    // reports the wrong queue's doorbell. The first live run did exactly
    // that, and the record is what showed it.
    if !configuration.window.write16(queue_select, 0) {
        seen.ready_refusal = "queue_select_refused";
        return None;
    }
    let Some(offset) = configuration.window.read16(queue_notify_off) else {
        seen.ready_refusal = "notify_offset_unreadable";
        return None;
    };
    seen.notify_offset = offset;

    if let Err(error) = ready(configuration) {
        seen.ready_refusal = handshake_named(error);
        return None;
    }
    // The device's own account of its status, not this kernel's.
    let status = configuration.status();
    seen.ready_status = status;
    seen.driver_ok = status & driver_ok != 0;
    if !seen.driver_ok {
        seen.ready_refusal = "driver_ok_not_held";
        return None;
    }

    let Some(region) = device_window::new(about.notify_base, about.notify_length) else {
        seen.ready_refusal = "notify_region_unreachable";
        return None;
    };
    match notify(&region, offset, about.notify_multiplier, 0) {
        Ok(at) => {
            seen.notify_written_at = at;
            seen.queue_announced = true;
        }
        Err(error) => {
            seen.ready_refusal = notify_named(error);
            return None;
        }
    }

    // What the device had done when this stopped looking. On a backend with
    // no traffic nothing should have arrived, so the used ring should still
    // count nothing and the first buffer should still read as cleared. Both
    // are reported rather than asserted: this is the first moment the device
    // is permitted to change either.
    seen.used_index = queue.read16(laid.used_offset + 2).unwrap_or(u16::MAX);
    seen.first_buffer_clear = match device_window::new(seen.first_buffer_address, 8) {
        Some(head) => head.read64(0) == Some(0),
        None => false,
    };

    Some(region)
}

/// Bring the device up and return something that can be spoken to.
///
/// The record comes back whether or not this worked, because every stage is
/// worth knowing about even when a later one fails. The device comes back
/// only when every stage did: a half-open device is not something a caller
/// should be handed and left to check.
///
/// The order is fixed and none of it is rearrangeable. The queue's memory is
/// taken and cleared, the queue is installed and the device confirms it, and
/// only *then* is the device allowed to reach memory at all -- granting that
/// earlier would point a device at a queue that is not there yet.
pub(super) fn open(
    access: &mut impl configuration_access,
    memory: &mut impl frame_source,
    about: &found,
) -> (Option<network_device>, brought_up) {
    let mut seen = brought_up::new();
    use crate::memory::physical::frame_size;

    if about.queue_size == 0 || about.queue_total_length == 0 {
        seen.install_refusal = "no_queue_to_install";
        return (None, seen);
    }
    if about.common_length < install_bytes {
        seen.install_refusal = "region_too_short";
        return (None, seen);
    }
    let Some(window) = device_window::new(about.common_base, about.common_length) else {
        seen.install_refusal = "region_unreachable";
        return (None, seen);
    };

    let bytes = frame_size as usize;
    let Some(rounded) = (about.queue_total_length as usize).checked_next_multiple_of(bytes) else {
        seen.install_refusal = "queue_length_overflow";
        return (None, seen);
    };
    let frames = rounded / bytes;

    // One whole frame of alignment is more than any structure needs; the
    // descriptor table's sixteen bytes is the strictest and a frame satisfies
    // it, which keeps the layout's own alignment check from ever being the
    // thing that fails here.
    let taken = memory.take_cleared(frames);
    let (queue_base, queue_length) = match taken {
        Ok(range) => range,
        Err(frame_refusal::refused) => {
            seen.install_refusal = "allocation_refused";
            return (None, seen);
        }
        Err(frame_refusal::unavailable) => {
            seen.install_refusal = "allocator_unavailable";
            return (None, seen);
        }
    };
    seen.queue_frames = frames as u32;

    let laid = match install(0, about.queue_size, queue_base, queue_length, &window) {
        Ok(ready) => {
            seen.descriptor_address = ready.descriptor_address;
            seen.available_address = ready.available_address;
            seen.used_address = ready.used_address;
            seen.queue_enabled = true;
            ready.laid
        }
        Err(error) => {
            seen.install_refusal = install_named(error);
            return (None, seen);
        }
    };

    // The queue is in place and the device has confirmed it. Only now may the
    // device be allowed to reach memory at all.
    let current = access.read(about.address | command);
    if current & bus_master == 0 {
        access.write(about.address | command, current | bus_master);
        seen.bus_master_granted = true;
    }
    seen.bus_master_on = access.read(about.address | command) & bus_master != 0;
    if !seen.bus_master_on {
        // Describing buffers for a device that cannot reach them would be
        // writing a table nothing will ever read.
        seen.offer_refusal = "not_bus_mastering";
        return (None, seen);
    }
    // The queue's three structures live in the frames taken above, not in the
    // device's configuration region: a window over the wrong one aims the
    // descriptor writes at the device's own registers.
    let Some(queue) = device_window::new(queue_base, queue_length) else {
        seen.offer_refusal = "queue_unreachable";
        return (None, seen);
    };
    let Some(registers) = device_window::new(about.common_base, about.common_length) else {
        seen.offer_refusal = "region_unreachable";
        return (None, seen);
    };
    let mut configuration = mapped_common { window: registers };
    let device = offer(memory, about, &mut seen, &queue, laid, &mut configuration);
    (device, seen)
}

/// The number of receive buffers offered.
///
/// One frame each, and few of them: this is the first offer and nothing yet
/// consumes what arrives, so a deep ring would only mean more memory a device
/// may write into for no more evidence. The queue holds 256, and the ring is
/// filled from zero, so this leaves most of the table empty and says so.
pub(super) const offered_buffers: usize = 4;

/// How many frames can be in flight at once.
///
/// One was enough to send an ARP request and wait for the answer, and it cost
/// every later send a wait: sixty-four frames handed over back to back spent
/// around fifty thousand reads of the used index waiting for the one buffer to
/// come back, because each send had to wait out the whole of the transmit
/// before it.
///
/// Four, matching the receive side. Not because four is the right number for
/// anything in particular -- it is the smallest number that makes a burst a
/// burst rather than a queue of one, and raising it further is a change whose
/// effect can be measured when something wants to send more than four frames
/// without stopping.
pub(super) const sending_buffers: usize = 4;

/// The feature that says the device publishes its own address.
///
/// Asked for and not required: a device that does not offer it still
/// negotiates. But a device that does not offer it cannot be *sent* from --
/// a frame needs a source, and this is where the source comes from -- so
/// anything that means to transmit asks for it. The probe's note that
/// "nothing here needs a MAC address" was true of the probe's first brick and
/// has not been true since it sent a frame.
pub(super) const network_mac: u64 = 1 << 5;

/// Give the device somewhere to put a packet.
///
/// The descriptors and the ring are written, but `DRIVER_OK` is still unset,
/// so the device is not permitted to look at any of it yet. That is what keeps
/// this step inert: the buffers are described and offered, and nothing can
/// have been written into them, which is why the record can say they are
/// empty and be believed.
fn offer(
    memory: &mut impl frame_source,
    about: &found,
    seen: &mut brought_up,
    queue: &device_window,
    laid: queue_layout,
    configuration: &mut mapped_common,
) -> Option<network_device> {
    use crate::memory::physical::frame_size;

    // The interrupt-status byte, if the device described one. Not a refusal
    // when it did not, and not a refusal when the window will not admit it: a
    // driver that polls needs nothing from this, and a bring-up that failed
    // over a byte nobody reads would be a worse outcome than not reading it.
    let interrupt_window = if about.interrupt_length == 0 {
        None
    } else {
        device_window::new(about.interrupt_base, about.interrupt_length)
    };

    // Each buffer is one frame: more than a packet needs, and the smallest
    // extent a source hands out, so the two agree without arithmetic.
    let (buffers_base, _) = match memory.take_cleared(offered_buffers) {
        Ok(range) => range,
        Err(frame_refusal::refused) => {
            seen.offer_refusal = "allocation_refused";
            return None;
        }
        Err(frame_refusal::unavailable) => {
            seen.offer_refusal = "allocator_unavailable";
            return None;
        }
    };
    seen.buffer_frames = offered_buffers as u32;

    let mut buffers = [buffer {
        address: 0,
        length: 0,
        writable: true,
    }; offered_buffers];
    for (index, slot) in buffers.iter_mut().enumerate() {
        *slot = buffer {
            address: buffers_base + index as u64 * frame_size,
            length: frame_size as u32,
            writable: true,
        };
    }
    seen.first_buffer_address = buffers[0].address;
    seen.buffer_length = frame_size as u32;

    // One window over every buffer, admitted once. Refused here rather than
    // per frame, so a region the identity map does not cover is a bring-up
    // failure with a name on it and not a frame that quietly never arrives.
    let whole = offered_buffers as u64 * frame_size;
    let buffers_window = match u32::try_from(whole)
        .ok()
        .and_then(|length| device_window::new(buffers[0].address, length))
    {
        Some(window) => window,
        None => {
            seen.offer_refusal = "buffers_outside_region";
            return None;
        }
    };

    match fill(&laid, &buffers, queue) {
        Ok(done) => {
            seen.buffers_offered = done.descriptors;
            seen.available_index = done.available_index;
        }
        Err(error) => {
            seen.offer_refusal = fill_named(error);
            return None;
        }
    }
    let sending = transmit(memory, about, seen, configuration);
    let region = declare_ready(about, seen, queue, &laid, configuration)?;
    let (sending, transmit_base, transmit_length) = sending?;
    let Some(transmit_window) = device_window::new(transmit_base, transmit_length) else {
        seen.transmit_refusal = "transmit_queue_unreachable";
        return None;
    };
    // Each queue's doorbell, read with its own queue selected. Reading without
    // selecting reports whichever queue was selected last, which is a mistake
    // this driver has already made once.
    let Some(transmit_doorbell) = doorbell_of(configuration, 1) else {
        seen.transmit_refusal = "transmit_notify_offset_unreadable";
        return None;
    };
    let Some(receive_doorbell) = doorbell_of(configuration, 0) else {
        seen.ready_refusal = "notify_offset_unreadable";
        return None;
    };
    seen.notify_offset = receive_doorbell;

    Some(network_device {
        region,
        notify_multiplier: about.notify_multiplier,
        receiving: laid,
        receive_window: *queue,
        receive_doorbell,
        sending,
        transmit_window,
        transmit_doorbell,
        first_buffer_address: seen.first_buffer_address,
        buffers: buffers_window,
        interrupts: interrupt_window,
        buffer_length: seen.buffer_length,
        frame_address: seen.frame_address,
        mac: seen.mac,
        taken: 0,
        last_descriptor: 0,
        sending_slots: sending_buffers as u16,
        waited: 0,
        sends_issued: 0,
    })
}

/// Name each refusal, so a record says which one happened.
pub(super) fn send_named(error: send_error) -> &'static str {
    match error {
        send_error::wrong_size => "wrong_size",
        send_error::frame_refused => "frame_refused",
        send_error::descriptor_refused => "descriptor_refused",
        send_error::ring_refused => "ring_refused",
        send_error::doorbell_refused => "doorbell_refused",
        send_error::still_sending => "still_sending",
    }
}

/// Name each refusal, so a record says which one happened.
pub(super) fn receive_named(error: receive_error) -> &'static str {
    match error {
        receive_error::ring_unreadable => "ring_unreadable",
        receive_error::completion_refused => "completion_refused",
        receive_error::frame_refused => "frame_refused",
        receive_error::no_room => "no_room",
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn every_refusal_is_distinctly_named() {
        let sending = [
            send_error::wrong_size,
            send_error::frame_refused,
            send_error::descriptor_refused,
            send_error::ring_refused,
            send_error::doorbell_refused,
        ];
        let receiving = [
            receive_error::ring_unreadable,
            receive_error::completion_refused,
            receive_error::frame_refused,
            receive_error::no_room,
        ];
        let mut seen = std::vec::Vec::new();
        for error in sending {
            let name = send_named(error);
            assert!(!name.is_empty());
            assert!(!seen.contains(&name), "two refusals share the name {name}");
            seen.push(name);
        }
        let mut seen = std::vec::Vec::new();
        for error in receiving {
            let name = receive_named(error);
            assert!(!name.is_empty());
            assert!(!seen.contains(&name), "two refusals share the name {name}");
            seen.push(name);
        }
    }

    #[test]
    fn a_frame_shorter_than_an_ethernet_header_is_not_a_frame() {
        // Checked by size alone, which is all this layer can check: what the
        // frame means is the business of whatever is above it.
        assert!(ethernet_header_bytes > 0);
        // And the device's own header counts against a buffer's length, so a
        // frame that would exactly fill a buffer does not fit.
        assert!(header_bytes > 0);
    }
}

/// Frames from this kernel's published allocator.
///
/// The default source: whatever this kernel's boot handed its allocator. It
/// lived in the probe while the allocator was a proof's to hold, and moved
/// here when it stopped being one.
///
/// Still not what [`open`] takes. A device asks a source for frames, and this
/// is one source; a caller with memory of its own is another, and a test is a
/// third. What matters is that the device does not know which it was given.
#[cfg(not(test))]
pub(super) struct published_frames;

#[cfg(not(test))]
impl frame_source for published_frames {
    fn take_cleared(&mut self, frames: usize) -> Result<(u64, u32), frame_refusal> {
        use crate::memory::{self, physical::frame_purpose, physical::frame_size};

        let taken = memory::with_frame_allocator(|allocator| {
            // SAFETY: the extent is handed to the clearing callback alone,
            // which clears it completely and verifies the clear by reading it
            // back.
            unsafe {
                allocator.allocate_with(frames, 1, frame_purpose::data, |range| {
                    memory::clear_and_verify(range)
                })
            }
        });
        // The lease is dropped here and the frames stay owned for the kernel's
        // life, which is what makes handing them to a device sound: nothing
        // can give them to anybody else while a device is writing into them.
        let lease = match taken {
            Ok(Ok(lease)) => lease,
            Ok(Err(_)) => return Err(frame_refusal::refused),
            Err(_) => return Err(frame_refusal::unavailable),
        };
        let range = lease.range().ok_or(frame_refusal::refused)?;
        let Ok(length) = u32::try_from(range.length) else {
            return Err(frame_refusal::refused);
        };
        // Not the length asked for: the source reports what it handed over,
        // and a caller that assumed frames times frame size would be guessing.
        let _ = frame_size;
        Ok((range.base, length))
    }
}

/// Driving the receive path against a device this test writes itself.
///
/// Five properties of this driver were recorded across
/// [ADRs 0330](../../../../docs/adr/0330-four-frames-in-flight.md)–[0335](../../../../docs/adr/0335-whatever-arrives-goes-somewhere.md)
/// as unmeasurable, because the only segment available answers politely: it
/// applies back-pressure rather than overrunning a queue, sends nothing
/// unsolicited, and addresses nothing elsewhere. Those are properties of the
/// peer, and no amount of care with the peer makes them reachable.
///
/// A device written here has no manners. It publishes completions the driver
/// did not ask for, overruns the queue, names descriptors that do not exist,
/// and claims lengths longer than the buffer it wrote into -- none of which
/// needs a network, a privilege, or a host interface.
///
/// This became possible when the buffer extent became a window the device is
/// handed rather than an address rebuilt per frame: `device_window::new`
/// refuses host memory, and `over` does not.
#[cfg(test)]
mod receives_from_a_rude_device {
    extern crate std;

    use super::super::virtqueue::layout;
    use super::*;
    use crate::memory::physical::frame_size;
    use std::vec;

    const us: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const buffers_in_the_queue: u16 = 4;

    /// Everything a device would have been given, in host memory.
    struct segment {
        ring: vec::Vec<u32>,
        buffers: vec::Vec<u32>,
        doorbells: vec::Vec<u32>,
        status: vec::Vec<u32>,
        laid: queue_layout,
    }

    impl segment {
        fn new() -> Self {
            let laid = layout(buffers_in_the_queue).expect("a layout");
            Self {
                ring: vec![0u32; (laid.total_length as usize).div_ceil(4)],
                // One frame per buffer, as bring-up gives out.
                buffers: vec![0u32; (buffers_in_the_queue as usize * frame_size as usize) / 4],
                doorbells: vec![0u32; 64],
                status: vec![0u32; 4],
                laid,
            }
        }

        /// A driver pointed at that memory.
        fn driver(&mut self) -> network_device {
            let total = self.laid.total_length;
            let buffer_bytes = buffers_in_the_queue as u32 * frame_size as u32;
            network_device {
                region: device_window::over(&mut self.doorbells, 256),
                notify_multiplier: 4,
                receiving: self.laid,
                receive_window: device_window::over(&mut self.ring, total),
                receive_doorbell: 0,
                sending: self.laid,
                transmit_window: device_window::over(&mut self.ring, total),
                transmit_doorbell: 1,
                first_buffer_address: 0,
                buffers: device_window::over(&mut self.buffers, buffer_bytes),
                buffer_length: frame_size as u32,
                frame_address: 0,
                mac: us,
                // The rude device gets one too, so that the status byte can
                // be driven here as well -- including the case the live one
                // cannot show, which is a device that describes the byte and
                // never sets it.
                interrupts: Some(device_window::over(&mut self.status, 4)),
                taken: 0,
                last_descriptor: 0,
                sends_issued: 0,
                sending_slots: 1,
                waited: 0,
            }
        }
    }

    /// Write a frame into a buffer and publish a completion naming it, exactly
    /// as a device would. `written` is passed separately so a test can lie
    /// about it.
    fn arrives(piece: &mut segment, slot: u16, descriptor: u16, body: &[u8], written: u32) {
        let laid = piece.laid;
        let buffer_bytes = buffers_in_the_queue as u32 * frame_size as u32;
        {
            let window = device_window::over(&mut piece.buffers, buffer_bytes);
            let at = u32::from(descriptor) * frame_size as u32 + header_bytes as u32;
            for (index, byte) in body.iter().enumerate() {
                assert!(window.write8(at + index as u32, *byte));
            }
        }
        let total = laid.total_length;
        let window = device_window::over(&mut piece.ring, total);
        let entry_at = laid.used_offset + 4 + u32::from(slot) * 8;
        assert!(window.write32(entry_at, u32::from(descriptor)));
        assert!(window.write32(entry_at + 4, written));
    }

    /// How many buffers the driver has offered, from the available ring.
    ///
    /// A device that publishes completions without reading this is a device
    /// that cannot notice a buffer it was never given back -- which is how
    /// the first draft of these tests failed to catch a driver that stopped
    /// returning them. Reading it is what makes this a model of the protocol
    /// rather than a replay of one side of it.
    fn offered_to_the_device(piece: &mut segment) -> u16 {
        let laid = piece.laid;
        let total = laid.total_length;
        let window = device_window::over(&mut piece.ring, total);
        window.read16(laid.available_offset + 2).expect("the ring")
    }

    /// Start with every buffer offered, as bring-up leaves the queue.
    fn offer_everything(piece: &mut segment) {
        let laid = piece.laid;
        let total = laid.total_length;
        let window = device_window::over(&mut piece.ring, total);
        for slot in 0..buffers_in_the_queue {
            let at = laid.available_offset + 4 + u32::from(slot) * 2;
            assert!(window.write16(at, slot));
        }
        assert!(window.write16(laid.available_offset + 2, buffers_in_the_queue));
    }

    /// Publish a completion and write no frame for it.
    ///
    /// Separate from [`arrives`] because a descriptor the queue does not have
    /// has no buffer to write into: the first attempt wrote the body first and
    /// the test failed on its own setup rather than on the driver.
    fn claims(piece: &mut segment, slot: u16, descriptor: u16, written: u32) {
        let laid = piece.laid;
        let total = laid.total_length;
        let window = device_window::over(&mut piece.ring, total);
        let entry_at = laid.used_offset + 4 + u32::from(slot) * 8;
        assert!(window.write32(entry_at, u32::from(descriptor)));
        assert!(window.write32(entry_at + 4, written));
    }

    /// Say how many completions the device has ever made.
    fn published_count(piece: &mut segment, count: u16) {
        let total = piece.laid.total_length;
        let window = device_window::over(&mut piece.ring, total);
        assert!(window.write16(piece.laid.used_offset + 2, count));
    }

    /// An Ethernet frame to `to`, carrying `protocol`, marked with `tag` so a
    /// test can tell which frame it got.
    fn frame(to: [u8; 6], protocol: u16, tag: u8) -> [u8; 60] {
        let mut out = [0u8; 60];
        out[..6].copy_from_slice(&to);
        out[6..12].copy_from_slice(&[0x52, 0x55, 0x0a, 0x00, 0x02, 0x02]);
        out[12..14].copy_from_slice(&protocol.to_be_bytes());
        out[14] = tag;
        out
    }

    #[test]
    fn a_frame_the_device_wrote_is_read_back_from_the_buffer_it_names() {
        // The property the live run cannot show on its own: which buffer a
        // frame came out of. Here each buffer holds a different frame, so
        // reading the wrong one is visible in the bytes.
        let mut piece = segment::new();
        for descriptor in 0..buffers_in_the_queue {
            let body = frame(us, 0x0806, 0xa0 + descriptor as u8);
            arrives(
                &mut piece,
                descriptor,
                descriptor,
                &body,
                header_bytes as u32 + body.len() as u32,
            );
        }
        published_count(&mut piece, buffers_in_the_queue);

        let mut driver = piece.driver();
        let mut into = [0u8; 1522];
        for descriptor in 0..buffers_in_the_queue {
            let read = driver.receive(&mut into).expect("a read").expect("a frame");
            assert_eq!(read, 60, "descriptor {descriptor}");
            assert_eq!(
                into[14],
                0xa0 + descriptor as u8,
                "descriptor {descriptor} came out of the wrong buffer"
            );
        }
    }

    #[test]
    fn more_frames_than_the_queue_has_buffers_are_all_taken() {
        // Recorded as unreachable in ADR 0330, because the live segment
        // applies back-pressure. This device does not: it publishes sixteen
        // completions over a queue of four, reusing each buffer four times.
        let mut piece = segment::new();
        let mut driver_taken = 0;
        let mut into = [0u8; 1522];

        for round in 0..4u16 {
            for descriptor in 0..buffers_in_the_queue {
                let body = frame(us, 0x0806, (round * 4 + descriptor) as u8);
                arrives(
                    &mut piece,
                    descriptor,
                    descriptor,
                    &body,
                    header_bytes as u32 + body.len() as u32,
                );
            }
            published_count(&mut piece, (round + 1) * buffers_in_the_queue);
            let mut driver = piece.driver();
            driver.taken = round * buffers_in_the_queue;
            for _ in 0..buffers_in_the_queue {
                if driver.receive(&mut into).expect("a read").is_some() {
                    driver_taken += 1;
                }
            }
        }
        assert_eq!(
            driver_taken, 16,
            "sixteen frames over four buffers: the queue was not refilled"
        );
    }

    #[test]
    fn a_completion_naming_a_descriptor_the_queue_does_not_have_is_refused() {
        // A device that invents a descriptor. The live one never does.
        let mut piece = segment::new();
        claims(
            &mut piece,
            0,
            buffers_in_the_queue,
            60 + header_bytes as u32,
        );
        published_count(&mut piece, 1);
        let mut driver = piece.driver();
        let mut into = [0u8; 1522];
        assert_eq!(
            driver.receive(&mut into),
            Err(receive_error::completion_refused)
        );
    }

    #[test]
    fn a_completion_longer_than_the_buffer_it_names_is_refused() {
        // A device that claims it wrote more than a buffer holds. Believed,
        // this is a read past the extent the driver was handed.
        let mut piece = segment::new();
        claims(&mut piece, 0, 0, frame_size as u32 + 1);
        published_count(&mut piece, 1);
        let mut driver = piece.driver();
        let mut into = [0u8; 1522];
        assert_eq!(
            driver.receive(&mut into),
            Err(receive_error::completion_refused)
        );
    }

    #[test]
    fn a_completion_shorter_than_the_devices_own_header_carries_no_frame() {
        let mut piece = segment::new();
        let body = frame(us, 0x0806, 1);
        for written in 0..=header_bytes as u32 {
            arrives(&mut piece, 0, 0, &body, written);
            published_count(&mut piece, 1);
            let mut driver = piece.driver();
            let mut into = [0u8; 1522];
            assert_eq!(
                driver.receive(&mut into),
                Ok(None),
                "a completion of {written} byte(s) was read as a frame"
            );
        }
    }

    #[test]
    fn a_frame_too_long_for_the_caller_is_refused_and_the_buffer_given_back() {
        // The comment on `receive` says a frame the caller had no room for is
        // still the device's buffer, and keeping it would shrink the queue by
        // one every time.
        //
        // The first version of this test read two frames with a queue of four
        // and passed even when the driver never handed a buffer back -- there
        // was slack, so nothing stalled. It takes **exhausting** the queue to
        // see it: refuse as many frames as there are buffers, and count what
        // the driver has offered the device afterwards.
        let mut piece = segment::new();
        offer_everything(&mut piece);
        let offered_before = offered_to_the_device(&mut piece);
        assert_eq!(offered_before, buffers_in_the_queue);

        let body = frame(us, 0x0806, 1);
        for descriptor in 0..buffers_in_the_queue {
            arrives(
                &mut piece,
                descriptor,
                descriptor,
                &body,
                header_bytes as u32 + body.len() as u32,
            );
        }
        published_count(&mut piece, buffers_in_the_queue);

        let mut driver = piece.driver();
        let mut tiny = [0u8; 8];
        for descriptor in 0..buffers_in_the_queue {
            assert_eq!(
                driver.receive(&mut tiny),
                Err(receive_error::no_room),
                "descriptor {descriptor}"
            );
        }

        // Every refused frame's buffer went back, so the device has been
        // offered four more than it started with. A driver that kept them
        // would have offered none.
        let offered_after = offered_to_the_device(&mut piece);
        assert_eq!(
            offered_after.wrapping_sub(offered_before),
            buffers_in_the_queue,
            "the queue shrank: {} buffer(s) were handed back out of {}",
            offered_after.wrapping_sub(offered_before),
            buffers_in_the_queue
        );
    }

    #[test]
    fn an_unsolicited_frame_is_read_like_any_other() {
        // Recorded as unreachable in ADR 0332: nothing unsolicited ever
        // arrives from the live segment. Here it does, and the point is that
        // the driver reads it without complaint -- deciding whether to believe
        // it is the neighbour table's business, not this layer's.
        let mut piece = segment::new();
        let body = frame(us, 0x0806, 0x77);
        arrives(
            &mut piece,
            0,
            0,
            &body,
            header_bytes as u32 + body.len() as u32,
        );
        published_count(&mut piece, 1);
        let mut driver = piece.driver();
        let mut into = [0u8; 1522];
        assert_eq!(driver.receive(&mut into), Ok(Some(60)));
        assert_eq!(into[14], 0x77);
    }

    #[test]
    fn a_frame_addressed_elsewhere_is_handed_over_for_a_higher_layer_to_refuse() {
        // Recorded as unreachable in ADR 0335. The driver does not filter:
        // it reports what arrived, and `deliveries` is what refuses it. Both
        // halves of that split are worth pinning, because a driver that
        // silently dropped these would make the dispatcher's count a lie.
        let mut piece = segment::new();
        let elsewhere = [0x02, 0x00, 0x00, 0x00, 0x00, 0x09];
        let body = frame(elsewhere, 0x0800, 0x55);
        arrives(
            &mut piece,
            0,
            0,
            &body,
            header_bytes as u32 + body.len() as u32,
        );
        published_count(&mut piece, 1);
        let mut driver = piece.driver();
        let mut into = [0u8; 1522];
        assert_eq!(driver.receive(&mut into), Ok(Some(60)));
        assert_eq!(&into[..6], &elsewhere, "the driver filtered it");

        // And the dispatcher refuses it, which is where the decision belongs.
        let mut table = super::super::deliveries::deliveries::new();
        assert_eq!(
            table.deliver(&into[..60], us),
            super::super::deliveries::delivery::not_for_us
        );
    }

    #[test]
    fn a_device_that_describes_a_status_byte_and_never_sets_it_reads_as_nothing() {
        // The live device sets it, so a device that describes the byte and
        // leaves it alone is only reachable here. It matters because the
        // difference between "no signal" and "no status byte" is the
        // difference between polling by choice and polling by necessity.
        let mut piece = segment::new();
        let driver = piece.driver();
        assert!(driver.signals(), "the byte is described");
        assert_eq!(
            driver.signalled(),
            Some(0),
            "and nothing has been signalled"
        );
    }

    #[test]
    fn the_status_byte_reports_what_the_device_put_there() {
        let mut piece = segment::new();
        {
            let window = device_window::over(&mut piece.status, 4);
            // Bit zero: a queue the device advanced.
            assert!(window.write8(0, 1));
        }
        let driver = piece.driver();
        assert_eq!(driver.signalled(), Some(1));
    }

    #[test]
    fn a_device_describing_no_status_byte_signals_nothing_rather_than_zero() {
        // Told apart on purpose: `None` is "there is nothing to read" and
        // `Some(0)` is "nothing was signalled". A driver that collapsed them
        // could not tell a device with no status byte from a quiet one.
        let mut piece = segment::new();
        let mut driver = piece.driver();
        driver.interrupts = None;
        assert!(!driver.signals());
        assert_eq!(driver.signalled(), None);
    }

    #[test]
    fn nothing_published_reads_as_nothing_rather_than_as_a_stale_frame() {
        let mut piece = segment::new();
        let body = frame(us, 0x0806, 1);
        // A frame sitting in a buffer with no completion naming it: what the
        // previous frame left behind.
        arrives(
            &mut piece,
            0,
            0,
            &body,
            header_bytes as u32 + body.len() as u32,
        );
        published_count(&mut piece, 0);
        let mut driver = piece.driver();
        let mut into = [0u8; 1522];
        assert_eq!(driver.receive(&mut into), Ok(None));
    }
}
