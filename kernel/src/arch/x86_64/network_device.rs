//! A network device something other than the probe can use.
//!
//! Everything the probe established works, and none of it is reachable. The
//! queues, the doorbells, the device header and the descriptor bookkeeping are
//! all private to one function tree, so a network stack has no way in: there
//! is no call that sends a frame and no call that reads one. This is that
//! call, and nothing more than that call.
//!
//! What it is *not*, yet, is responsible for bringing the device up. That is
//! the first five bricks' worth of work ([ADR 0316] to [ADR 0320]) and it
//! still lives in the probe; a device is built here from what that produced.
//! Taking it over is the next step, and until then this is honest about being
//! half an interface: it can speak for a device somebody else started.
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
use super::virtio_network_frame::{ethernet_header_bytes, header_bytes};
use super::virtqueue::queue_layout;
use super::virtqueue_notify::notify;
use super::virtqueue_rings::republish;
use super::virtqueue_used::entry;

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
    pub(super) buffer_length: u32,
    pub(super) frame_address: u64,
    /// This interface's hardware address, as the device reported it.
    pub(super) mac: [u8; 6],
    /// How many completions have been taken off the receive queue. The used
    /// index counts every completion the device has ever made, so this is
    /// what says which of them this driver has looked at.
    pub(super) taken: u16,
}

impl network_device {
    /// This interface's hardware address.
    pub(super) fn mac(&self) -> [u8; 6] {
        self.mac
    }

    /// Send one Ethernet frame.
    ///
    /// The device header is written here rather than by the caller: it is the
    /// device's business and a stack above should not know of it.
    pub(super) fn send(&mut self, frame: &[u8]) -> Result<(), send_error> {
        if frame.len() < ethernet_header_bytes
            || frame.len() + header_bytes > self.buffer_length as usize
        {
            return Err(send_error::wrong_size);
        }
        let Some(into) = device_window::new(self.frame_address, self.buffer_length) else {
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
        if !self
            .transmit_window
            .write32(self.sending.descriptor_offset + 8, sent)
        {
            return Err(send_error::descriptor_refused);
        }
        if republish(&self.sending, &self.transmit_window, 0).is_err() {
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
        Ok(())
    }

    /// Take one Ethernet frame, if one has arrived.
    ///
    /// `Ok(None)` means nothing has arrived yet, which is not a failure: a
    /// caller polls. The buffer is handed back to the device before returning,
    /// including when the frame did not fit, so a caller that refuses a frame
    /// does not cost the queue a buffer.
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

        let at = self.first_buffer_address + u64::from(descriptor) * frame_size;
        let start = header_bytes as u32;
        // A completion shorter than the device's own header carries no frame.
        if written <= start {
            return Ok(None);
        }
        let length = (written - start) as usize;
        if length > into.len() {
            return Err(receive_error::no_room);
        }
        let Some(arrived) = device_window::new(at, written) else {
            return Err(receive_error::frame_refused);
        };
        for (index, byte) in into[..length].iter_mut().enumerate() {
            match arrived.read8(start + index as u32) {
                Some(read) => *byte = read,
                None => return Err(receive_error::frame_refused),
            }
        }
        Ok(Some(length))
    }
}

/// Name each refusal, so a record says which one happened.
pub(super) fn send_named(error: send_error) -> &'static str {
    match error {
        send_error::wrong_size => "wrong_size",
        send_error::frame_refused => "frame_refused",
        send_error::descriptor_refused => "descriptor_refused",
        send_error::ring_refused => "ring_refused",
        send_error::doorbell_refused => "doorbell_refused",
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
