//! The bytes a virtio network device is handed to transmit.
//!
//! A transmit buffer is not just an Ethernet frame. The device reads a header
//! first, whose fields describe what it should do about checksums and
//! segmentation, and only then the frame itself. The header's length is fixed
//! by the features that were agreed: a device that agreed VIRTIO_F_VERSION_1
//! uses the twelve-byte header, whatever else was negotiated.
//!
//! Nothing here chooses to offload anything. Every header field is left zero,
//! which tells the device the frame is complete as given: checksums already
//! in place, no segmentation wanted. That is the only arrangement whose
//! correctness depends on nothing but the bytes written here, and a kernel
//! with no network stack behind it has nothing to offload anyway.

/// The header a VERSION_1 device reads before the frame.
pub(super) const header_bytes: usize = 12;

/// The smallest Ethernet frame worth sending: two addresses, a type, and
/// enough payload to reach the medium's minimum without padding.
const address_bytes: usize = 6;
const ethertype_bytes: usize = 2;
pub(super) const ethernet_header_bytes: usize = address_bytes * 2 + ethertype_bytes;

/// Where the parts of an ARP request sit inside the payload, and what this
/// kernel puts in them. ARP is chosen because it is the smallest well-formed
/// thing a host can say on an Ethernet segment, it asks for nothing this
/// kernel would have to understand the answer to, and a device that drops it
/// has still had to read it.
const arp_bytes: usize = 28;

/// A frame this kernel is willing to put on the wire.
pub(super) const frame_bytes: usize = ethernet_header_bytes + arp_bytes;

/// The frame this kernel transmits, with no device header: that is written by
/// the interface, which is whose business it is.
pub(super) const transmit_bytes: usize = frame_bytes;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum frame_error {
    /// The buffer handed over is not long enough for header and frame.
    too_short,
}

/// The ethertypes this kernel writes.
pub(super) const arp_type: [u8; 2] = [0x08, 0x06];
pub(super) const internet_type: [u8; 2] = [0x08, 0x00];

/// Write the device header and an Ethernet header, and say where the payload
/// begins.
///
/// Everything a frame carries sits after the same two headers, so this writes
/// them once and leaves the payload to whoever knows what it means. The
/// returned offset is where that payload starts, which is the only thing a
/// caller needs to know about either header.
pub(super) fn envelope(
    into: &mut [u8],
    to: [u8; 6],
    from: [u8; 6],
    carrying: [u8; 2],
    payload_bytes: usize,
) -> Result<usize, frame_error> {
    let wanted = header_bytes + ethernet_header_bytes + payload_bytes;
    if into.len() < wanted {
        return Err(frame_error::too_short);
    }
    // The device's header. Every field zero: no offload is asked for, so the
    // device transmits the frame as it stands.
    for byte in into[..header_bytes].iter_mut() {
        *byte = 0;
    }
    let at = ethernet(&mut into[header_bytes..], to, from, carrying, payload_bytes)?;
    Ok(header_bytes + at)
}

/// Write just the Ethernet header, without the device's.
///
/// The device header belongs to the device, and a caller that hands its frame
/// to [`network_device::send`] should not be writing one. That is what this is
/// for: the same fourteen bytes [`envelope`] writes, at the start of the
/// buffer rather than twelve bytes into it. `envelope` is written in terms of
/// it, so the two cannot disagree about the layout.
///
/// [`network_device::send`]: super::network_device::network_device::send
pub(super) fn ethernet(
    into: &mut [u8],
    to: [u8; 6],
    from: [u8; 6],
    carrying: [u8; 2],
    payload_bytes: usize,
) -> Result<usize, frame_error> {
    let wanted = ethernet_header_bytes + payload_bytes;
    if into.len() < wanted {
        return Err(frame_error::too_short);
    }
    into[..address_bytes].copy_from_slice(&to);
    into[address_bytes..address_bytes * 2].copy_from_slice(&from);
    into[address_bytes * 2..ethernet_header_bytes].copy_from_slice(&carrying);
    Ok(ethernet_header_bytes)
}

/// Write an ARP request from `mac` asking who has `target`, into `into`.
///
/// Returns how many bytes the frame is, which is not the length of the buffer:
/// a device told to read the whole buffer would transmit whatever followed.
///
/// No device header. This used to write one, because the frame went straight
/// into a transmit buffer; frames now go through [`network_device::send`],
/// which writes the device's own twelve bytes itself. A frame that carried one
/// already would have it written twice and the real frame pushed twelve bytes
/// down.
///
/// [`network_device::send`]: super::network_device::network_device::send
pub(super) fn build(
    into: &mut [u8],
    mac: [u8; 6],
    sender: [u8; 4],
    target: [u8; 4],
) -> Result<usize, frame_error> {
    // Broadcast, because the answer is not known yet: that is what asking is.
    let at = ethernet(into, [0xff; address_bytes], mac, arp_type, arp_bytes)?;

    // ARP: a request, over Ethernet, about IPv4.
    let arp = &mut into[at..at + arp_bytes];
    arp[0..2].copy_from_slice(&[0x00, 0x01]);
    arp[2..4].copy_from_slice(&[0x08, 0x00]);
    arp[4] = address_bytes as u8;
    arp[5] = 4;
    arp[6..8].copy_from_slice(&[0x00, 0x01]);
    arp[8..14].copy_from_slice(&mac);
    arp[14..18].copy_from_slice(&sender);
    // Who is being asked is unknown, which is the point of asking.
    arp[18..24].copy_from_slice(&[0x00; address_bytes]);
    arp[24..28].copy_from_slice(&target);

    Ok(transmit_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const mac: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const sender: [u8; 4] = [10, 0, 2, 15];
    const target: [u8; 4] = [10, 0, 2, 2];

    #[test]
    fn the_ethernet_header_is_the_same_bytes_with_and_without_the_device_header() {
        // `envelope` is written in terms of `ethernet`, so this asserts they
        // agree rather than hoping two copies stay in step: a frame built for
        // the device interface and one built for a raw queue carry the same
        // fourteen bytes, at a different offset.
        let to = [1, 2, 3, 4, 5, 6];
        let from = [7, 8, 9, 10, 11, 12];

        let mut whole = [0xaau8; header_bytes + ethernet_header_bytes + 4];
        let at = envelope(&mut whole, to, from, arp_type, 4).unwrap();
        assert_eq!(at, header_bytes + ethernet_header_bytes);

        let mut bare = [0xaau8; ethernet_header_bytes + 4];
        let bare_at = ethernet(&mut bare, to, from, arp_type, 4).unwrap();
        assert_eq!(bare_at, ethernet_header_bytes);

        assert_eq!(
            &whole[header_bytes..header_bytes + ethernet_header_bytes],
            &bare[..ethernet_header_bytes]
        );
        // And the device header is cleared by the one that writes it, while
        // the bare one does not touch anything before the frame.
        assert!(whole[..header_bytes].iter().all(|byte| *byte == 0));

        let mut small = [0u8; ethernet_header_bytes];
        assert_eq!(
            ethernet(&mut small, to, from, arp_type, 4),
            Err(frame_error::too_short)
        );
    }

    #[test]
    fn the_device_is_told_to_read_the_frame_and_no_more() {
        // A buffer far longer than the frame: the length returned is the
        // frame's, not the buffer's, or the device would transmit whatever
        // happened to follow it in memory.
        let mut buffer = [0xaau8; 4096];
        assert_eq!(build(&mut buffer, mac, sender, target), Ok(transmit_bytes));
        // Fourteen of Ethernet and twenty-eight of ARP. It was 54 while this
        // wrote the device's twelve-byte header too.
        assert_eq!(transmit_bytes, 42);
        // Everything past the frame is untouched, which is what makes the
        // returned length the only thing keeping it off the wire.
        assert!(buffer[transmit_bytes..].iter().all(|byte| *byte == 0xaa));
    }

    #[test]
    fn the_frame_carries_no_device_header() {
        // It used to. The device's twelve bytes are now written by the
        // interface that sends the frame, so a frame carrying one would have
        // it written twice and the real frame pushed twelve bytes down -- the
        // device would read an Ethernet header out of the middle of an ARP
        // body. The first byte of the frame is the first byte of the
        // destination address, which for a question is broadcast.
        let mut buffer = [0xaau8; transmit_bytes];
        build(&mut buffer, mac, sender, target).unwrap();
        assert_eq!(&buffer[..6], &[0xff; 6]);
        assert_eq!(transmit_bytes, ethernet_header_bytes + arp_bytes);
    }

    #[test]
    fn the_frame_says_who_sent_it_and_asks_who_has_the_target() {
        let mut buffer = [0u8; transmit_bytes];
        build(&mut buffer, mac, sender, target).unwrap();
        let frame = &buffer[..];
        // Broadcast, because the answer is not known yet.
        assert_eq!(&frame[..6], &[0xff; 6]);
        // From this device, by the address the device itself published.
        assert_eq!(&frame[6..12], &mac);
        assert_eq!(&frame[12..14], &[0x08, 0x06]);
        let arp = &frame[14..];
        // Request, Ethernet, IPv4, with the two lengths the names imply.
        assert_eq!(&arp[..2], &[0x00, 0x01]);
        assert_eq!(&arp[2..4], &[0x08, 0x00]);
        assert_eq!(arp[4], 6);
        assert_eq!(arp[5], 4);
        assert_eq!(&arp[6..8], &[0x00, 0x01]);
        // The sender is named twice, once per layer, and both must agree or a
        // receiver is entitled to ignore the whole thing.
        assert_eq!(&arp[8..14], &frame[6..12]);
        assert_eq!(&arp[14..18], &sender);
        // The target's hardware address is what is being asked for, so it is
        // the one field left empty.
        assert_eq!(&arp[18..24], &[0x00; 6]);
        assert_eq!(&arp[24..28], &target);
    }

    #[test]
    fn a_buffer_too_short_for_the_frame_is_refused_before_anything_is_written() {
        for length in 0..transmit_bytes {
            let mut buffer = [0xaau8; transmit_bytes];
            assert_eq!(
                build(&mut buffer[..length], mac, sender, target),
                Err(frame_error::too_short)
            );
            // Refused whole: a partly built frame in a buffer the device may
            // already have been told about is worse than none.
            assert!(buffer.iter().all(|byte| *byte == 0xaa));
        }
    }
}
