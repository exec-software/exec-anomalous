//! Check an inert offer from a retired Ny planner against the reviewed
//! template. No address, grant or mapping permission comes from its output.
#![forbid(unsafe_code)]

const page_bytes: usize = 4096;
const policy_offset: usize = 0x1f40;
pub(super) const bindings: usize = 5;
const transfers: usize = bindings + 2;
pub(super) const offer_bytes: usize = 16 * transfers;
const address_bytes: usize = 8 * (2 + bindings);

/// Only these completed, pre-admission decisions can permit a new file.
/// An error from any other stage stays terminal even if its text matches.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum refusal {
    declined,
    policy,
    digest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum image_error {
    refused(refusal),
    fatal(&'static str),
}

impl From<&'static str> for image_error {
    fn from(reason: &'static str) -> Self {
        Self::fatal(reason)
    }
}

impl image_error {
    pub(super) const fn reason(self) -> &'static str {
        match self {
            Self::refused(refusal::declined) => "ny_plan_declined",
            Self::refused(refusal::policy) => "ny_plan_policy_mismatch",
            Self::refused(refusal::digest) => "ny_plan_digest_mismatch",
            Self::fatal(reason) => reason,
        }
    }
}

// The Ny planner rejects headers, sections, directories or imports before
// writing any spans (1..=5). A broken span writer (6), runtime failure
// (70), missing exit or unexpected mutation is a terminal planner fault.
pub(super) fn check_planner_exit(
    status: Option<i32>,
    unchanged: bool,
    offer: &[u8; offer_bytes],
) -> Result<(), image_error> {
    if !unchanged {
        return Err("ny_plan_input_changed".into());
    }
    match status {
        Some(0) => Ok(()),
        Some(1..=5) if offer.iter().all(|&byte| byte == 0) => {
            Err(image_error::refused(refusal::declined))
        }
        _ => Err("ny_plan_planner_failed".into()),
    }
}

#[derive(Clone, Copy)]
struct span<'a> {
    start: usize,
    source: &'a [u8],
}

pub(super) struct admitted<'a> {
    template: &'a [u8],
    spans: [span<'a>; transfers],
    pub input_bytes: usize,
}

impl<'a> admitted<'a> {
    pub(super) fn check(
        template: &'a [u8],
        base: u64,
        peer: u64,
        input: &'a [u8],
        offer: &[u8; offer_bytes],
    ) -> Result<Self, image_error> {
        let policy = template
            .get(policy_offset..)
            .filter(|bytes| bytes.len() == address_bytes + offer_bytes)
            .ok_or("ny_plan_policy_size")?;
        let (addresses, expected) = policy.split_at(address_bytes);
        let word = |i: usize| u64::from_le_bytes(core::array::from_fn(|j| addresses[8 * i + j]));
        let entry = word(0);
        let data = word(1);
        let limit = base
            .checked_add(policy_offset as u64)
            .ok_or("ny_plan_bounds")?;
        // Only the first page executes. All bindings precede the PE
        // entry, and its original RIP-relative IAT distance is one page.
        if !base.is_multiple_of(page_bytes as u64)
            || !(base < peer && peer < entry && entry < base + page_bytes as u64)
            || data != entry + page_bytes as u64
            || data >= limit
        {
            return Err("ny_plan_layout".into());
        }
        for i in 2..bindings + 2 {
            if !(peer..entry).contains(&word(i)) || (2..i).any(|j| word(j) == word(i)) {
                return Err("ny_plan_target".into());
            }
        }

        let mut spans = [span {
            start: 0,
            source: &[],
        }; transfers];
        let mut used = [false; bindings];
        let mut cursor = (entry - base) as usize;
        let data_start = (data - base) as usize;
        for (i, record) in offer.chunks_exact(16).enumerate() {
            let field =
                |n: usize| u32::from_le_bytes(core::array::from_fn(|j| record[4 * n + j])) as usize;
            let (source, offset, relative, length) = (field(0), field(1), field(2), field(3));
            // All fields are u32, and all offsets below are widened to
            // 64-bit usize before addition. The template is two pages.
            let start = (entry - base) as usize + relative;
            let end = start + length;
            if start != cursor
                || length == 0
                || end > policy_offset
                || template[start..end].iter().any(|byte| *byte != 0)
            {
                return Err("ny_plan_destination".into());
            }
            let bytes = match (i, source) {
                (0, 0) if end <= page_bytes => input,
                (last, 0) if last == transfers - 1 => input,
                (1..=bindings, 1)
                    if length == 8 && offset.is_multiple_of(8) && offset / 8 < bindings =>
                {
                    if core::mem::replace(&mut used[offset / 8], true) {
                        return Err("ny_plan_binding_reused".into());
                    }
                    &addresses[16..]
                }
                _ => return Err("ny_plan_source".into()),
            };
            spans[i] = span {
                start,
                source: bytes
                    .get(offset..offset + length)
                    .ok_or("ny_plan_source_extent")?,
            };
            cursor = if i == 0 { data_start } else { end };
        }
        // A broken planner must not get another attempt. Check every
        // span before treating a different placement as an image refusal.
        if expected != offer {
            return Err(image_error::refused(refusal::policy));
        }
        Ok(Self {
            template,
            spans,
            input_bytes: input.len(),
        })
    }

    pub(super) fn copied_bytes(&self) -> usize {
        self.spans.iter().map(|s| s.source.len()).sum()
    }

    pub(super) fn populate(&self, destination: &mut [u8]) -> Result<(), &'static str> {
        if destination != self.template {
            return Err("ny_plan_template_mismatch");
        }
        for span in self.spans {
            destination[span.start..span.start + span.source.len()].copy_from_slice(span.source);
        }
        Ok(())
    }

    /// Read back the entire sealed image, including every untouched gap.
    pub(super) fn verify(&self, mut matches: impl FnMut(usize, &[u8]) -> bool) -> bool {
        let mut cursor = 0;
        for span in self.spans {
            if !matches(cursor, &self.template[cursor..span.start])
                || !matches(span.start, span.source)
            {
                return false;
            }
            cursor = span.start + span.source.len();
        }
        matches(cursor, &self.template[cursor..])
    }
}

// The fixed byte count is an input bound, never a request to allocate.
// The final word separates binary data from the later console input.
pub(super) const input_length: usize = 9_864;

pub(super) fn receive_image(
    input: &mut [u8],
    mut read: impl FnMut(&mut [u8]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let mut prefix = [0; 8];
    read(&mut prefix)?;
    if &prefix[..4] != b"NYI1" {
        return Err("ny_plan_frame_invalid");
    }
    if input.len() != input_length || prefix[4..] != (input_length as u32).to_le_bytes() {
        return Err("ny_plan_length_invalid");
    }
    read(input)?;
    let mut end = [0; 4];
    read(&mut end)?;
    if &end != b"END1" {
        return Err("ny_plan_trailer_invalid");
    }
    Ok(())
}

/// Validate each frame before its delivery. Each input delivery
/// has one length-preserving write attempt. The host checks the application's result.
#[cfg(any(test, feature = "ny_filter_peer_test"))]
pub(super) mod filter {
    use super::{admitted, page_bytes};
    use core::fmt;

    const capacity: usize = 16;
    pub(crate) const state_limit: usize = 0x400;
    pub(crate) const zeroed_bytes: usize = 8192;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) struct text {
        bytes: [u8; capacity],
        length: u8,
    }

    // A tagged first length requests one more host decision after the first
    // write commits. Ordinary frames still validate both deliveries up front.
    const live: u8 = 0x80;

    // Keep both earlier writes if the final response is missing or malformed.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum after_short {
        closed,
        waiting,
        delivered(text),
        refused(&'static str),
    }

    // Each completed read/write pair is verified before the next input
    // replaces it. No transcript or fixed list of deliveries lives here.
    #[cfg(any(test, feature = "ny_selectable_peer_test"))]
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum stream_state {
        open,
        eof,
        refused(&'static str),
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum continuation {
        // A key is a single unframed byte. Even a one-byte filter input
        // must keep its distinct write, exit and transcript rules.
        #[cfg(any(test, feature = "ny_selectable_peer_test"))]
        key,
        #[cfg(any(test, feature = "ny_selectable_peer_test"))]
        stream {
            prior_deliveries: usize,
            prior_bytes: usize,
            state: stream_state,
        },
        waiting {
            supervised: bool,
        },
        read_failed,
        write_failed(text),
        write_short {
            input: text,
            accepted: u8,
            after: after_short,
        },
        closed,
        delivered(text),
        refused(&'static str),
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) struct frame {
        first: text,
        second: continuation,
    }

    impl frame {
        #[cfg(any(test, feature = "ny_selectable_peer_test"))]
        pub(crate) fn receive_key(
            mut read: impl FnMut(&mut [u8]) -> Result<(), &'static str>,
        ) -> Result<Self, &'static str> {
            let mut key = [0];
            read(&mut key)?;
            Ok(Self {
                first: text::from_bytes(&key)?,
                second: continuation::key,
            })
        }

        pub(crate) const fn is_filter(&self) -> bool {
            #[cfg(any(test, feature = "ny_selectable_peer_test"))]
            if matches!(self.second, continuation::key) {
                return false;
            }
            true
        }

        pub(crate) fn receive(
            mut read: impl FnMut(&mut [u8]) -> Result<(), &'static str>,
        ) -> Result<Self, &'static str> {
            let mut length = [0];
            read(&mut length)?;
            let interactive = length[0] & live != 0;
            let size = usize::from(length[0] & !live);
            let mut bytes = [0; 2 * capacity];
            let limit = if interactive { capacity } else { bytes.len() };
            if !(1..=limit).contains(&size) {
                return Err("ny_vessel_peer_input_length");
            }
            let body = &mut bytes[..size];
            read(body)?;
            let (first, rest) = body.split_at(size.min(capacity));
            Ok(Self {
                first: text::from_bytes(first)?,
                second: if interactive {
                    continuation::waiting { supervised: false }
                } else if rest.is_empty() {
                    continuation::closed
                } else {
                    continuation::delivered(text::from_bytes(rest)?)
                },
            })
        }

        pub(crate) fn waiting_capacity(&self) -> Option<usize> {
            match self.second {
                continuation::waiting { .. } => Some(self.first.as_bytes().len()),
                continuation::write_short {
                    accepted,
                    after: after_short::waiting,
                    ..
                } => Some(usize::from(accepted)),
                _ => None,
            }
        }

        /// Only the opening live filter in a supervised pair may receive
        /// an explicit device outcome. It never carries into a new file.
        #[cfg(any(test, feature = "ny_selectable_peer_test"))]
        pub(crate) fn supervise(mut self) -> Result<Self, &'static str> {
            if !matches!(self.second, continuation::waiting { supervised: false }) {
                return Err("ny_vessel_peer_live_required");
            }
            self.second = continuation::waiting { supervised: true };
            Ok(self)
        }

        #[cfg(any(test, feature = "ny_selectable_peer_test"))]
        pub(crate) fn stream(mut self) -> Result<Self, &'static str> {
            if !matches!(self.second, continuation::waiting { supervised: false }) {
                return Err("ny_vessel_peer_live_required");
            }
            self.second = continuation::stream {
                prior_deliveries: 0,
                prior_bytes: 0,
                state: stream_state::open,
            };
            Ok(self)
        }

        /// Counts exclude the current pair, which still has its own observations.
        #[cfg(any(test, feature = "ny_selectable_peer_test"))]
        pub(crate) const fn stream_history(&self) -> Option<(usize, usize)> {
            match self.second {
                continuation::stream {
                    prior_deliveries,
                    prior_bytes,
                    ..
                } => Some((prior_deliveries, prior_bytes)),
                _ => None,
            }
        }

        /// A new line is visible only after validation. EOF or a refusal
        /// leaves the just-committed pair intact for the final release check.
        #[cfg(any(test, feature = "ny_selectable_peer_test"))]
        pub(crate) fn resume_stream(
            &mut self,
            mut read: impl FnMut(&mut [u8]) -> Result<(), &'static str>,
        ) -> Result<bool, &'static str> {
            let continuation::stream {
                prior_deliveries,
                prior_bytes,
                state: stream_state::open,
            } = self.second
            else {
                return Err("ny_vessel_peer_not_waiting");
            };
            let limit = self.first.as_bytes().len();
            let mut next = || {
                let mut length = [0];
                read(&mut length)?;
                if length[0] == 0 {
                    return Ok(None);
                }
                read_text(&mut read, length[0], limit).map(Some)
            };
            let state = match next() {
                Ok(Some(input)) => {
                    // Leave room for all request bodies, payloads, exit and
                    // suite totals in the kernel's machine-sized counters.
                    let pair_limit =
                        capacity + size_of::<anomalous_abi::rite_session_input_request_v1>();
                    let max_pairs = (usize::MAX - size_of::<u64>()) / pair_limit;
                    if prior_deliveries >= max_pairs - 1 {
                        stream_state::refused("ny_vessel_stream_count_exhausted")
                    } else {
                        self.second = continuation::stream {
                            prior_deliveries: prior_deliveries + 1,
                            prior_bytes: prior_bytes + limit,
                            state: stream_state::open,
                        };
                        self.first = input;
                        return Ok(true);
                    }
                }
                Ok(None) => stream_state::eof,
                Err(reason) => stream_state::refused(reason),
            };
            self.second = continuation::stream {
                prior_deliveries,
                prior_bytes,
                state,
            };
            Ok(false)
        }

        pub(crate) const fn read_failed(&self) -> bool {
            matches!(self.second, continuation::read_failed)
        }

        pub(crate) const fn write_failed(&self) -> bool {
            matches!(self.second, continuation::write_failed(_))
        }

        pub(crate) const fn short_write(&self) -> Option<usize> {
            match self.second {
                continuation::write_short { accepted, .. } => Some(accepted as usize),
                _ => None,
            }
        }

        /// Resolve each live prompt once. The PE retries with the previous
        /// write count as its capacity. With no valid further delivery, let
        /// it observe EOF and retain any refusal until both tasks retire.
        pub(crate) fn resume(
            &mut self,
            mut read: impl FnMut(&mut [u8]) -> Result<(), &'static str>,
        ) -> Result<(), &'static str> {
            let limit = self
                .waiting_capacity()
                .ok_or("ny_vessel_peer_not_waiting")?;
            if let continuation::write_short { after, .. } = &mut self.second {
                // There is exactly one more ordinary delivery. Neither EOF
                // nor another device decision is a valid answer here.
                let mut length = [0];
                *after =
                    match read(&mut length).and_then(|()| read_text(&mut read, length[0], limit)) {
                        Ok(input) => after_short::delivered(input),
                        Err(reason) => after_short::refused(reason),
                    };
                return Ok(());
            }
            let mut next = || {
                let mut length = [0];
                read(&mut length)?;
                // The first supervised prompt can limit the second write.
                // Validate the entire input, including the uncommitted suffix,
                // before publishing the delivery or changing its outcome.
                let supervised = matches!(self.second, continuation::waiting { supervised: true });
                let tag = length[0];
                let mut accepted = [0];
                match tag {
                    0 => return Ok(continuation::closed),
                    0xff if supervised => return Ok(continuation::read_failed),
                    0xfc..=0xfe if supervised => {
                        if tag != 0xfe {
                            read(&mut accepted)?;
                        }
                        read(&mut length)?;
                        if accepted[0] >= length[0] || (tag != 0xfe && accepted[0] == 0) {
                            return Err("ny_vessel_peer_input_length");
                        }
                    }
                    _ => {}
                }
                let input = read_text(&mut read, length[0], limit)?;
                Ok(match tag {
                    0xfe => continuation::write_failed(input),
                    0xfc | 0xfd => continuation::write_short {
                        input,
                        accepted: accepted[0],
                        after: if tag == 0xfc {
                            after_short::waiting
                        } else {
                            after_short::closed
                        },
                    },
                    _ => continuation::delivered(input),
                })
            };
            self.second = next().unwrap_or_else(continuation::refused);
            Ok(())
        }

        pub(crate) fn finish(&self) -> Result<(), &'static str> {
            match self.second {
                #[cfg(any(test, feature = "ny_selectable_peer_test"))]
                continuation::stream { state, .. } => match state {
                    stream_state::open => Err("ny_vessel_peer_unanswered"),
                    stream_state::eof => Ok(()),
                    stream_state::refused(reason) => Err(reason),
                },
                continuation::waiting { .. }
                | continuation::write_short {
                    after: after_short::waiting,
                    ..
                } => Err("ny_vessel_peer_unanswered"),
                continuation::refused(reason)
                | continuation::write_short {
                    after: after_short::refused(reason),
                    ..
                } => Err(reason),
                _ => Ok(()),
            }
        }

        /// Number of deliveries retained for validation. A stream retains
        /// just the current delivery and counts prior pairs separately.
        pub(crate) const fn delivery_count(&self) -> usize {
            match self.second {
                continuation::write_short {
                    after: after_short::delivered(_),
                    ..
                } => 3,
                continuation::delivered(_)
                | continuation::write_failed(_)
                | continuation::write_short { .. } => 2,
                _ => 1,
            }
        }

        pub(crate) fn delivery(&self, sequence: u8) -> Option<&text> {
            match (sequence, &self.second) {
                (1, _) => Some(&self.first),
                (
                    2,
                    continuation::delivered(next)
                    | continuation::write_failed(next)
                    | continuation::write_short { input: next, .. },
                ) => Some(next),
                (
                    3,
                    continuation::write_short {
                        after: after_short::delivered(next),
                        ..
                    },
                ) => Some(next),
                _ => None,
            }
        }

        pub(crate) fn len(&self) -> usize {
            self.first.as_bytes().len()
                + self.delivery(2).map_or(0, |text| text.as_bytes().len())
                + self.delivery(3).map_or(0, |text| text.as_bytes().len())
        }
    }

    fn read_text(
        read: &mut impl FnMut(&mut [u8]) -> Result<(), &'static str>,
        length: u8,
        limit: usize,
    ) -> Result<text, &'static str> {
        let mut bytes = [0; capacity];
        let body = bytes[..limit]
            .get_mut(..usize::from(length))
            .filter(|body| !body.is_empty())
            .ok_or("ny_vessel_peer_input_length")?;
        read(body)?;
        text::from_bytes(body)
    }

    impl text {
        pub(crate) fn from_bytes(body: &[u8]) -> Result<Self, &'static str> {
            if !(1..=capacity).contains(&body.len()) {
                return Err("ny_vessel_peer_input_length");
            }
            if !body.iter().all(|byte| (b' '..=b'~').contains(byte)) {
                return Err("ny_vessel_peer_input_not_printable");
            }
            let mut bytes = [0; capacity];
            bytes[..body.len()].copy_from_slice(body);
            Ok(Self {
                bytes,
                length: body.len() as u8,
            })
        }

        pub(crate) fn as_bytes(&self) -> &[u8] {
            &self.bytes[..usize::from(self.length)]
        }
    }

    impl fmt::LowerHex for text {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            for byte in self.as_bytes() {
                write!(f, "{byte:02x}")?;
            }
            Ok(())
        }
    }

    impl admitted<'_> {
        /// The linked template and the PE keep the same two-page distance
        /// from entry to .data. The writable lease starts two pages after
        /// the image base, so both offsets are identical. Keep the used
        /// prefix below the region and the entire section below the mailbox.
        pub(crate) fn filter_data(&self, before_mailbox: &[u8]) -> Result<(), &'static str> {
            let start = self.spans[0].start;
            if !(state_limit..=page_bytes - capacity).contains(&start) {
                return Err("ny_plan_filter_layout");
            }
            let data = before_mailbox
                .get(start..start + zeroed_bytes)
                .ok_or("ny_plan_filter_extent")?;
            if data.iter().any(|&byte| byte != 0) {
                return Err("ny_plan_filter_not_zero");
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    fn receive(frame: &[u8], output: &mut [u8]) -> Result<usize, &'static str> {
        let mut cursor = 0;
        receive_image(output, |bytes| {
            let end = cursor + bytes.len();
            bytes.copy_from_slice(frame.get(cursor..end).ok_or("short_read")?);
            cursor = end;
            Ok(())
        })?;
        Ok(cursor)
    }

    #[test]
    fn consumes_only_the_exact_binary_frame() {
        let mut frame = [0xa5; input_length + 13];
        frame[..8].copy_from_slice(b"NYI1\x88\x26\0\0");
        frame[8..16].copy_from_slice(b"\0\r\n\xffEND1");
        frame[8 + input_length..].copy_from_slice(b"END1Q");
        let mut output = [0; input_length];
        assert_eq!(receive(&frame, &mut output), Ok(frame.len() - 1));
        assert_eq!(output, frame[8..8 + input_length]);
        for end in [
            0,
            3,
            7,
            8,
            9,
            input_length + 7,
            input_length + 8,
            input_length + 11,
        ] {
            assert_eq!(receive(&frame[..end], &mut output), Err("short_read"));
        }
        frame[8 + input_length] = b'X';
        assert_eq!(receive(&frame, &mut output), Err("ny_plan_trailer_invalid"));
    }

    #[test]
    fn refuses_unknown_version_or_length_before_reading_any_body() {
        let mut output = [0; input_length];
        assert_eq!(
            receive(b"NYI2\x88\x26\0\0", &mut output),
            Err("ny_plan_frame_invalid")
        );
        for n in [
            0,
            input_length as u32 - 1,
            input_length as u32 + 1,
            u32::MAX,
        ] {
            let mut prefix = *b"NYI1\0\0\0\0";
            prefix[4..].copy_from_slice(&n.to_le_bytes());
            assert_eq!(receive(&prefix, &mut output), Err("ny_plan_length_invalid"));
        }
        assert_eq!(
            receive(b"NYI1\x88\x26\0\0", &mut output[..input_length - 1]),
            Err("ny_plan_length_invalid")
        );
        assert_eq!(output, [0; input_length]);
    }

    fn receive_filter(mut input: &[u8]) -> Result<filter::frame, &'static str> {
        let value = filter::frame::receive(|bytes| {
            let (body, rest) = input.split_at_checked(bytes.len()).ok_or("short_read")?;
            bytes.copy_from_slice(body);
            input = rest;
            Ok(())
        })?;
        assert_eq!(input, b"!");
        Ok(value)
    }

    #[test]
    fn key_consumes_exactly_one_printable_byte_and_cannot_resume() {
        for byte in 0..=u8::MAX {
            let mut reads = 0;
            let received = filter::frame::receive_key(|bytes| {
                reads += 1;
                bytes.copy_from_slice(&[byte]);
                Ok(())
            });
            assert_eq!(reads, 1);
            if !(b' '..=b'~').contains(&byte) {
                assert_eq!(received, Err("ny_vessel_peer_input_not_printable"));
                continue;
            }
            let mut key = received.unwrap();
            let filter = receive_filter(&[1, byte, b'!']).unwrap();
            assert!(!key.is_filter());
            assert!(filter.is_filter());
            assert_eq!(key.delivery(1), filter.delivery(1));
            assert_eq!(key.len(), 1);
            assert_eq!(key.delivery_count(), 1);
            assert_eq!(key.delivery(2), None);
            assert_eq!(key.waiting_capacity(), None);
            assert_eq!(
                key.resume(|_| unreachable!()),
                Err("ny_vessel_peer_not_waiting")
            );
            assert_eq!(key.finish(), Ok(()));
        }
        assert_eq!(
            filter::frame::receive_key(|_| Err("short_read")),
            Err("short_read")
        );
    }

    #[test]
    fn filter_splits_one_frame_into_bounded_deliveries_without_overreading() {
        let body = b" abcdefghABCDEFG0123456789!@#$%~";
        for length in 1..=32 {
            let mut bytes = [b'!'; 34];
            bytes[0] = length as u8;
            bytes[1..=length].copy_from_slice(&body[..length]);
            let frame = receive_filter(&bytes[..length + 2]).unwrap();
            assert_eq!(frame.len(), length);
            assert_eq!(frame.delivery_count(), if length > 16 { 2 } else { 1 });
            assert_eq!(
                frame.delivery(1).unwrap().as_bytes(),
                &body[..length.min(16)]
            );
            assert_eq!(
                frame.delivery(2).map(filter::text::as_bytes),
                (length > 16).then(|| &body[16..length])
            );
            assert_eq!(frame.delivery(0), None);
            assert_eq!(frame.delivery(3), None);
        }
        assert_eq!(
            filter::text::from_bytes(&body[..17]),
            Err("ny_vessel_peer_input_length")
        );
    }

    fn resume_filter(frame: &mut filter::frame, mut input: &[u8]) -> Result<usize, &'static str> {
        let before = input.len();
        frame.resume(|bytes| {
            let (body, rest) = input.split_at_checked(bytes.len()).ok_or("short_read")?;
            bytes.copy_from_slice(body);
            input = rest;
            Ok(())
        })?;
        Ok(before - input.len())
    }

    #[test]
    fn live_filter_waits_once_and_honours_every_previous_write_size() {
        for first in 1..=16 {
            let mut start = [b'A'; 18];
            start[0] = 0x80 | first as u8;
            start[first + 1] = b'!';
            let waiting = receive_filter(&start[..first + 2]).unwrap();
            assert_eq!(waiting.waiting_capacity(), Some(first));
            assert_eq!(waiting.delivery_count(), 1);
            assert_eq!(waiting.finish(), Err("ny_vessel_peer_unanswered"));
            for second in 0..=first {
                let mut frame = waiting;
                let mut response = [b' '; 18];
                response[0] = second as u8;
                assert_eq!(resume_filter(&mut frame, &response), Ok(1 + second));
                assert_eq!(frame.waiting_capacity(), None);
                assert_eq!(frame.len(), first + second);
                assert_eq!(frame.delivery(1), waiting.delivery(1));
                assert_eq!(frame.delivery_count(), if second == 0 { 1 } else { 2 });
                assert_eq!(
                    frame.delivery(2).map(filter::text::as_bytes),
                    (second != 0).then(|| &response[1..1 + second])
                );
                assert_eq!(frame.finish(), Ok(()));
                assert_eq!(
                    resume_filter(&mut frame, b""),
                    Err("ny_vessel_peer_not_waiting")
                );
            }
            let mut rejected = waiting;
            assert_eq!(resume_filter(&mut rejected, &[first as u8 + 1]), Ok(1));
            assert_eq!(rejected.finish(), Err("ny_vessel_peer_input_length"));
            assert_eq!(rejected.delivery(2), None);
        }
    }

    fn feed_stream(
        frame: &mut filter::frame,
        mut input: &[u8],
    ) -> Result<(bool, usize), &'static str> {
        let length = input.len();
        let more = frame.resume_stream(|bytes| {
            let (body, rest) = input.split_at_checked(bytes.len()).ok_or("short_read")?;
            bytes.copy_from_slice(body);
            input = rest;
            Ok(())
        })?;
        Ok((more, length - input.len()))
    }

    #[test]
    fn stream_counts_are_independent_of_the_retained_pair() {
        let mut frame = receive_filter(b"\x90abcdefghijklmnop!")
            .unwrap()
            .stream()
            .unwrap();
        assert_eq!(frame.stream_history(), Some((0, 0)));
        assert_eq!(frame.waiting_capacity(), None);
        assert_eq!(frame.supervise(), Err("ny_vessel_peer_live_required"));
        assert_eq!(frame.stream(), Err("ny_vessel_peer_live_required"));
        assert_eq!(
            frame.resume(|_| unreachable!()),
            Err("ny_vessel_peer_not_waiting")
        );
        let mut total = 16;
        for n in 1..=4096 {
            let size = 16 - (n - 1) / 256;
            let mut input = [b'~'; 18];
            input[0] = size as u8;
            assert_eq!(feed_stream(&mut frame, &input), Ok((true, size + 1)));
            assert_eq!(frame.stream_history(), Some((n, total)));
            assert_eq!(frame.delivery_count(), 1);
            assert_eq!(frame.len(), size);
            assert_eq!(frame.delivery(1).unwrap().as_bytes(), &input[1..=size]);
            assert_eq!(frame.delivery(2), None);
            assert_eq!(frame.finish(), Err("ny_vessel_peer_unanswered"));
            total += size;
        }
        assert_eq!(feed_stream(&mut frame, b"\x00!"), Ok((false, 1)));
        assert_eq!(frame.finish(), Ok(()));
        assert_eq!(frame.stream_history(), Some((4096, total - 1)));
        assert_eq!(
            frame.resume_stream(|_| unreachable!()),
            Err("ny_vessel_peer_not_waiting")
        );
    }

    #[test]
    fn stream_rejects_device_controls_and_never_reopens_after_a_bad_line() {
        let live = receive_filter(b"\x83ABC!").unwrap();
        for mut frame in [
            live,
            live.supervise().unwrap(),
            receive_filter(b"\x02AB!").unwrap(),
            receive_filter(b"\x11abcdefghijklmnopq!").unwrap(),
        ] {
            assert_eq!(frame.stream_history(), None);
            assert_eq!(
                frame.resume_stream(|_| unreachable!()),
                Err("ny_vessel_peer_not_waiting")
            );
            if frame != live {
                assert_eq!(frame.stream(), Err("ny_vessel_peer_live_required"));
            }
        }
        let mut start = live.stream().unwrap();
        assert_eq!(feed_stream(&mut start, b"\x02xy"), Ok((true, 3)));
        for (bytes, reason) in [
            (&b""[..], "short_read"),
            (b"\x02a", "short_read"),
            (b"\x02a\n", "ny_vessel_peer_input_not_printable"),
            (b"\x01\x7f", "ny_vessel_peer_input_not_printable"),
            (b"\x03xyz", "ny_vessel_peer_input_length"),
            (b"\xfc", "ny_vessel_peer_input_length"),
            (b"\xfd", "ny_vessel_peer_input_length"),
            (b"\xfe", "ny_vessel_peer_input_length"),
            (b"\xff", "ny_vessel_peer_input_length"),
        ] {
            let mut frame = start;
            assert!(!feed_stream(&mut frame, bytes).unwrap().0);
            assert_eq!(frame.finish(), Err(reason));
            assert_eq!(frame.stream_history(), Some((1, 3)));
            assert_eq!(frame.delivery(1).unwrap().as_bytes(), b"xy");
            assert_eq!(
                frame.resume_stream(|_| unreachable!()),
                Err("ny_vessel_peer_not_waiting")
            );
            assert_eq!(frame.finish(), Err(reason));
        }
    }

    #[test]
    fn read_failure_is_a_one_byte_decision_only_for_a_supervised_live_filter() {
        let waiting = receive_filter(b"\x82AB!").unwrap();
        for byte in 0..=u8::MAX {
            let mut supervised = waiting.supervise().unwrap();
            let mut ordinary = waiting;
            let reply = [byte, b'A', b'B', b'!'];
            let used = resume_filter(&mut supervised, &reply).unwrap();
            let normal = resume_filter(&mut ordinary, &reply).unwrap();
            // A supervised write consumes a length and, for a short write,
            // an accepted count. Both sample lengths exceed the capacity.
            let extra = match byte {
                0xfc | 0xfd => 2,
                0xfe => 1,
                _ => 0,
            };
            assert_eq!(used, normal + extra);
            assert!(!ordinary.read_failed());
            if byte == 0xff {
                assert_eq!(used, 1);
                assert_eq!(ordinary.finish(), Err("ny_vessel_peer_input_length"));
                assert!(supervised.read_failed());
                assert_eq!(supervised.delivery_count(), 1);
                assert_eq!(supervised.delivery(1), waiting.delivery(1));
                assert_eq!(supervised.delivery(2), None);
                assert_eq!(supervised.finish(), Ok(()));
            } else {
                assert_eq!(supervised, ordinary);
            }
            assert_eq!(
                resume_filter(&mut supervised, b"Z"),
                Err("ny_vessel_peer_not_waiting")
            );
            assert_eq!(supervised.supervise(), Err("ny_vessel_peer_live_required"));
        }
        for input in [&b"\x02AB!"[..], b"\x11ABCDEFGHIJKLMNOPQ!"] {
            assert_eq!(
                receive_filter(input).unwrap().supervise(),
                Err("ny_vessel_peer_live_required")
            );
        }
        for bytes in [&b""[..], b"\x02A", b"\x01\xff"] {
            let mut frame = waiting.supervise().unwrap();
            resume_filter(&mut frame, bytes).unwrap();
            assert!(frame.finish().is_err());
            assert!(!frame.read_failed());
        }
    }

    #[test]
    fn failed_write_requires_one_complete_supervised_delivery() {
        for capacity in 1..=16 {
            let mut start = [b'A'; 18];
            start[0] = 0x80 | capacity as u8;
            start[capacity + 1] = b'!';
            let waiting = receive_filter(&start[..capacity + 2]).unwrap();
            for length in 0..=u8::MAX {
                let mut reply = [b'B'; 19];
                reply[0] = 0xfe;
                reply[1] = length;
                let mut ordinary = waiting;
                assert_eq!(resume_filter(&mut ordinary, &reply), Ok(1));
                assert_eq!(ordinary.finish(), Err("ny_vessel_peer_input_length"));
                assert!(!ordinary.write_failed());

                let mut frame = waiting.supervise().unwrap();
                let consumed = resume_filter(&mut frame, &reply).unwrap();
                let size = usize::from(length);
                assert!(!frame.read_failed());
                assert_eq!(frame.delivery(1), waiting.delivery(1));
                if (1..=capacity).contains(&size) {
                    assert!(frame.write_failed());
                    assert_eq!(frame.delivery_count(), 2);
                    assert_eq!(frame.delivery(2).unwrap().as_bytes(), &reply[2..2 + size]);
                    assert_eq!(frame.len(), capacity + size);
                    assert_eq!(consumed, 2 + size);
                    assert_eq!(frame.finish(), Ok(()));
                } else {
                    assert_eq!(consumed, 2);
                    assert!(!frame.write_failed());
                    assert_eq!(frame.delivery(2), None);
                    assert_eq!(frame.finish(), Err("ny_vessel_peer_input_length"));
                }
                assert_eq!(
                    resume_filter(&mut frame, b"\xff"),
                    Err("ny_vessel_peer_not_waiting")
                );
            }
        }
        for (bytes, reason) in [
            (&b"\xfe"[..], "short_read"),
            (b"\xfe\x02A", "short_read"),
            (b"\xfe\x02A\n", "ny_vessel_peer_input_not_printable"),
        ] {
            let mut frame = receive_filter(b"\x82AB!").unwrap().supervise().unwrap();
            resume_filter(&mut frame, bytes).unwrap();
            assert_eq!(frame.finish(), Err(reason));
            assert!(!frame.read_failed() && !frame.write_failed());
            assert_eq!(frame.delivery_count(), 1);
        }
    }

    #[test]
    fn short_write_accepts_only_a_strict_prefix_of_a_supervised_delivery() {
        for capacity in 1..=16 {
            let mut start = [b'A'; 18];
            start[0] = 0x80 | capacity as u8;
            start[capacity + 1] = b'!';
            let waiting = receive_filter(&start[..capacity + 2]).unwrap();
            let mut ordinary = waiting;
            assert_eq!(resume_filter(&mut ordinary, b"\xfd\x01\x02CD"), Ok(1));
            assert_eq!(ordinary.finish(), Err("ny_vessel_peer_input_length"));
            for size in 0..=17 {
                for accepted in 0..=u8::MAX {
                    let mut reply = [b'B'; 21];
                    reply[..3].copy_from_slice(&[0xfd, accepted, size as u8]);
                    let mut frame = waiting.supervise().unwrap();
                    let consumed = resume_filter(&mut frame, &reply).unwrap();
                    assert_eq!(frame.delivery(1), waiting.delivery(1));
                    assert!(!frame.write_failed() && !frame.read_failed());
                    if size <= capacity && (1..size).contains(&usize::from(accepted)) {
                        assert_eq!(frame.finish(), Ok(()));
                        assert_eq!(consumed, 3 + size);
                        assert_eq!(frame.short_write(), Some(usize::from(accepted)));
                        assert_eq!(frame.delivery_count(), 2);
                        assert_eq!(frame.delivery(2).unwrap().as_bytes(), &reply[3..3 + size]);
                        assert_eq!(frame.len(), capacity + size);
                    } else {
                        assert_eq!(consumed, 3);
                        assert_eq!(frame.finish(), Err("ny_vessel_peer_input_length"));
                        assert_eq!(frame.short_write(), None);
                        assert_eq!(frame.delivery_count(), 1);
                    }
                    assert_eq!(
                        resume_filter(&mut frame, b"\x00"),
                        Err("ny_vessel_peer_not_waiting")
                    );
                }
            }
        }
    }

    #[test]
    fn a_supervised_short_write_can_bound_one_more_live_delivery() {
        let mut ordinary = receive_filter(b"\x90abcdefghijklmnop!").unwrap();
        let start = ordinary.supervise().unwrap();
        assert_eq!(resume_filter(&mut ordinary, b"\xfc\x01\x02CD"), Ok(1));
        assert_eq!(ordinary.finish(), Err("ny_vessel_peer_input_length"));
        for size in 2..=16 {
            for count in 1..size {
                let mut reply = [b'x'; 19];
                reply[..3].copy_from_slice(&[0xfc, count, size]);
                let mut waiting = start;
                assert_eq!(
                    resume_filter(&mut waiting, &reply),
                    Ok(3 + usize::from(size))
                );
                assert_eq!(waiting.waiting_capacity(), Some(usize::from(count)));
                assert_eq!(waiting.finish(), Err("ny_vessel_peer_unanswered"));
                assert_eq!(waiting.delivery_count(), 2);
                assert_eq!(waiting.supervise(), Err("ny_vessel_peer_live_required"));
                for length in 0..=17 {
                    let mut frame = waiting;
                    let mut next = [b'~'; 18];
                    next[0] = length;
                    let used = resume_filter(&mut frame, &next).unwrap();
                    if (1..=count).contains(&length) {
                        assert_eq!(used, 1 + usize::from(length));
                        assert_eq!(frame.finish(), Ok(()));
                        assert_eq!(frame.delivery_count(), 3);
                        assert_eq!(frame.delivery(3).unwrap().as_bytes(), &next[1..used]);
                        assert_eq!(frame.len(), 16 + usize::from(size + length));
                    } else {
                        assert_eq!(used, 1);
                        assert_eq!(frame.finish(), Err("ny_vessel_peer_input_length"));
                        assert_eq!(frame.delivery_count(), 2);
                        assert_eq!(frame.delivery(3), None);
                    }
                    assert_eq!(frame.waiting_capacity(), None);
                    assert_eq!(frame.delivery(1), waiting.delivery(1));
                    assert_eq!(frame.delivery(2), waiting.delivery(2));
                    assert_eq!(frame.short_write(), Some(usize::from(count)));
                    assert_eq!(
                        frame.resume(|_| unreachable!()),
                        Err("ny_vessel_peer_not_waiting")
                    );
                }
            }
        }
    }

    #[test]
    fn invalid_last_read_preserves_both_committed_writes() {
        let mut waiting = receive_filter(b"\x83ABC!").unwrap().supervise().unwrap();
        resume_filter(&mut waiting, b"\xfc\x02\x03DEF").unwrap();
        for (bytes, reason) in [
            (&b""[..], "short_read"),
            (b"\x02G", "short_read"),
            (b"\x02G\n", "ny_vessel_peer_input_not_printable"),
            (b"\xfc", "ny_vessel_peer_input_length"),
            (b"\xfd", "ny_vessel_peer_input_length"),
            (b"\xfe", "ny_vessel_peer_input_length"),
            (b"\xff", "ny_vessel_peer_input_length"),
        ] {
            let mut frame = waiting;
            resume_filter(&mut frame, bytes).unwrap();
            assert_eq!(frame.finish(), Err(reason));
            assert_eq!(frame.short_write(), Some(2));
            assert_eq!(frame.len(), 6);
            assert_eq!(frame.delivery(2).unwrap().as_bytes(), b"DEF");
            assert_eq!(frame.delivery(3), None);
            assert_eq!(frame.waiting_capacity(), None);
        }
    }

    #[test]
    fn short_write_checks_even_the_discarded_suffix_before_delivery() {
        for tag in [0xfc, 0xfd] {
            for (payload, reason) in [
                (&b""[..], "short_read"),
                (b"\x01", "short_read"),
                (b"\x01\x02A", "short_read"),
                (b"\x01\x02A\n", "ny_vessel_peer_input_not_printable"),
                (b"\x01\xff", "ny_vessel_peer_input_length"),
                (b"\x00\x02AB", "ny_vessel_peer_input_length"),
                (b"\x02\x02AB", "ny_vessel_peer_input_length"),
                (b"\x03\x02AB", "ny_vessel_peer_input_length"),
            ] {
                let mut frame = receive_filter(b"\x82AB!").unwrap().supervise().unwrap();
                let mut bytes = [tag; 5];
                bytes[1..=payload.len()].copy_from_slice(payload);
                resume_filter(&mut frame, &bytes[..=payload.len()]).unwrap();
                assert_eq!(frame.finish(), Err(reason));
                assert_eq!(frame.short_write(), None);
                assert_eq!(frame.delivery(2), None);
                assert_eq!(frame.waiting_capacity(), None);
            }
        }
    }

    #[test]
    fn live_filter_refuses_incomplete_or_nonprintable_input_without_losing_first_write() {
        for (bytes, reason) in [
            (&b""[..], "short_read"),
            (b"\x02a", "short_read"),
            (b"\x02a\n", "ny_vessel_peer_input_not_printable"),
            (b"\x01\xff", "ny_vessel_peer_input_not_printable"),
            (b"\x81A", "ny_vessel_peer_input_length"),
        ] {
            let mut frame = receive_filter(b"\x82Ab!").unwrap();
            resume_filter(&mut frame, bytes).unwrap();
            assert_eq!(frame.finish(), Err(reason));
            assert_eq!(frame.delivery(1).unwrap().as_bytes(), b"Ab");
            assert_eq!(frame.delivery(2), None);
            assert_eq!(
                resume_filter(&mut frame, b"\x01X"),
                Err("ny_vessel_peer_not_waiting")
            );
            assert_eq!(frame.finish(), Err(reason));
        }
        for tag in [0x80, 0x91, 0xa0, 0xff] {
            assert_eq!(receive_filter(&[tag]), Err("ny_vessel_peer_input_length"));
        }
        assert_eq!(
            receive_filter(b"\x81\n!"),
            Err("ny_vessel_peer_input_not_printable")
        );
        assert_eq!(receive_filter(b"\x82A"), Err("short_read"));
        let mut fixed = receive_filter(b"\x02Ab!").unwrap();
        assert_eq!(
            resume_filter(&mut fixed, b"\x01X"),
            Err("ny_vessel_peer_not_waiting")
        );
        assert_eq!(fixed.finish(), Ok(()));
    }

    #[test]
    fn filter_refuses_invalid_frames_including_a_bad_or_short_second_delivery() {
        for frame in [&b""[..], b"\x01", b"\x03ab", b"\x11abcdefghijklmnop"] {
            assert_eq!(receive_filter(frame), Err("short_read"));
        }
        for count in [0, 33, 255] {
            assert_eq!(receive_filter(&[count]), Err("ny_vessel_peer_input_length"));
        }
        for byte in [0, 31, 127, 255] {
            for index in [1, 16, 17, 32] {
                let mut bytes = [b'A'; 33];
                bytes[0] = 32;
                bytes[index] = byte;
                assert_eq!(
                    receive_filter(&bytes),
                    Err("ny_vessel_peer_input_not_printable")
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const base: u64 = 0x6000_0000_1000;
    const peer: u64 = base + 8;
    const size: usize = policy_offset + address_bytes + offer_bytes;
    const input: &[u8] = b"1234abcd";
    const cases: [[u32; 4]; transfers] = [
        [0, 0, 0, 4],
        [1, 32, 4096, 8],
        [1, 16, 4104, 8],
        [1, 24, 4112, 8],
        [1, 8, 4120, 8],
        [1, 0, 4128, 8],
        [0, 4, 4136, 4],
    ];

    fn fixture(records: [[u32; 4]; transfers]) -> ([u8; size], [u8; offer_bytes]) {
        let mut template = [0; size];
        template[96] = 0xcc;
        let mut offer = [0; offer_bytes];
        for (dest, value) in offer.chunks_exact_mut(4).zip(records.into_iter().flatten()) {
            dest.copy_from_slice(&value.to_le_bytes());
        }
        let (addresses, expected) = template[policy_offset..].split_at_mut(address_bytes);
        for (dest, offset) in addresses
            .chunks_exact_mut(8)
            .zip([64, 4160, 16, 24, 32, 40, 48])
        {
            dest.copy_from_slice(&(base + offset).to_le_bytes());
        }
        expected.copy_from_slice(&offer);
        (template, offer)
    }

    #[test]
    fn only_an_explicit_clean_decline_can_be_retried() {
        let mut offer = [0; offer_bytes];
        assert_eq!(check_planner_exit(Some(0), true, &offer), Ok(()));
        for code in 1..=255 {
            let error = check_planner_exit(Some(code), true, &offer).unwrap_err();
            if code <= 5 {
                assert_eq!(error, image_error::refused(refusal::declined));
            } else {
                assert!(matches!(error, image_error::fatal(_)));
            }
            assert!(matches!(
                check_planner_exit(Some(code), false, &offer),
                Err(image_error::fatal(_))
            ));
        }
        assert!(matches!(
            check_planner_exit(None, true, &offer),
            Err(image_error::fatal(_))
        ));
        offer[offer_bytes - 1] = 1;
        assert!(matches!(
            check_planner_exit(Some(1), true, &offer),
            Err(image_error::fatal(_))
        ));
        for decision in [refusal::declined, refusal::policy, refusal::digest] {
            let error = image_error::refused(decision);
            assert_ne!(image_error::from(error.reason()), error);
        }
    }

    #[test]
    fn binds_by_index_and_verifies_every_byte() {
        let (template, offer) = fixture(cases);
        let plan = admitted::check(&template, base, peer, input, &offer).unwrap();
        let mut image = template;
        assert_eq!(plan.input_bytes, 8);
        assert_eq!(plan.copied_bytes(), 48);
        plan.populate(&mut image).unwrap();
        assert_eq!(&image[64..68], b"1234");
        assert_eq!(&image[4160..4168], &(base + 48).to_le_bytes());
        assert_eq!(&image[4200..4204], b"abcd");
        assert_eq!(image[96], 0xcc);
        let valid = |bytes: &[u8]| plan.verify(|i, span| &bytes[i..i + span.len()] == span);
        assert!(valid(&image));
        assert!(plan.populate(&mut image).is_err());
        for i in [0, 64, 96, 4160, 4200, size - 1] {
            image[i] ^= 1;
            assert!(!valid(&image));
            image[i] ^= 1;
        }
    }

    #[test]
    fn sections_cannot_cross_or_exchange_permission_domains() {
        let (mut template, offer) = fixture(cases);
        for (entry, data) in [(64, 192), (64, 4161), (4096, 8192), (4095, 8191)] {
            template[policy_offset..policy_offset + 8]
                .copy_from_slice(&(base + entry).to_le_bytes());
            template[policy_offset + 8..policy_offset + 16]
                .copy_from_slice(&(base + data).to_le_bytes());
            assert!(matches!(
                admitted::check(&template, base, peer, input, &offer),
                Err(image_error::fatal(_))
            ));
        }
        let mut records = cases;
        records[0][3] = 4096 - 64;
        let (mut template, offer) = fixture(records);
        template[96] = 0;
        let large_input = [0; 4096];
        assert!(admitted::check(&template, base, peer, &large_input, &offer).is_ok());
        records[0][3] += 1;
        let (mut template, offer) = fixture(records);
        template[96] = 0;
        assert!(admitted::check(&template, base, peer, &large_input, &offer).is_err());
    }

    #[test]
    fn filter_data_is_clear_and_disjoint_from_state_and_mailbox() {
        let (mut template, offer) = fixture(cases);
        let mut writable = [0; 3 * page_bytes];
        for start in [
            filter::state_limit - 1,
            filter::state_limit,
            0xb40,
            page_bytes - 15,
        ] {
            let entry = base + start as u64;
            template[policy_offset..policy_offset + 8].copy_from_slice(&entry.to_le_bytes());
            template[policy_offset + 8..policy_offset + 16]
                .copy_from_slice(&(entry + page_bytes as u64).to_le_bytes());
            let plan = admitted::check(&template, base, peer, input, &offer);
            if start == page_bytes - 15 {
                // This late an entry would overlap the linked policy too.
                assert!(plan.is_err());
                continue;
            }
            let plan = plan.unwrap();
            if start < filter::state_limit {
                assert_eq!(plan.filter_data(&writable), Err("ny_plan_filter_layout"));
                continue;
            }
            let end = start + filter::zeroed_bytes;
            assert_eq!(
                plan.filter_data(&writable[..end - 1]),
                Err("ny_plan_filter_extent")
            );
            assert_eq!(plan.filter_data(&writable[..end]), Ok(()));
            for index in [start, start + page_bytes, end - 1] {
                writable[index] = 1;
                assert_eq!(plan.filter_data(&writable), Err("ny_plan_filter_not_zero"));
                writable[index] = 0;
            }
        }
    }

    #[test]
    fn only_a_well_formed_alternate_placement_can_be_retried() {
        let (template, mut offer) = fixture(cases);
        for i in 0..offer_bytes {
            offer[i] ^= 1;
            assert!(admitted::check(&template, base, peer, input, &offer).is_err());
            offer[i] ^= 1;
        }
        let mut alternate = cases;
        alternate[1][1] = cases[2][1];
        alternate[2][1] = cases[1][1];
        let (_, alternate) = fixture(alternate);
        assert_eq!(
            admitted::check(&template, base, peer, input, &alternate).err(),
            Some(image_error::refused(refusal::policy))
        );
        for end in 0..transfers {
            let mut partial = offer;
            partial[end * 16..].fill(0);
            assert!(matches!(
                admitted::check(&template, base, peer, input, &partial),
                Err(image_error::fatal(_))
            ));
        }
    }

    #[test]
    fn even_matching_policy_cannot_authorize_invalid_copies() {
        for (row, field, value) in [
            (0, 0, 1),
            (0, 3, 0),
            (0, 3, 129),
            (1, 1, 0),
            (1, 1, 1),
            (1, 1, 40),
            (1, 3, 7),
            (2, 2, 4096),
            (2, 2, 4105),
            (3, 0, 2),
            (4, 2, u32::MAX),
            (6, 1, u32::MAX),
            (6, 3, u32::MAX),
        ] {
            let mut records = cases;
            records[row][field] = value;
            let (template, offer) = fixture(records);
            assert!(matches!(
                admitted::check(&template, base, peer, input, &offer),
                Err(image_error::fatal(_))
            ));
        }
        let (mut template, offer) = fixture(cases);
        assert!(admitted::check(&template[..size - 1], base, peer, input, &offer).is_err());
        assert!(admitted::check(&template, base, peer, &input[..7], &offer).is_err());
        for i in [64, 4160, 4203, policy_offset + 18] {
            template[i] ^= 1;
            assert!(matches!(
                admitted::check(&template, base, peer, input, &offer),
                Err(image_error::fatal(_))
            ));
            template[i] ^= 1;
        }
    }
}
