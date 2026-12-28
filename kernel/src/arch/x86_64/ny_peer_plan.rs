//! Check an inert offer from a retired Ny planner against the reviewed
//! template. No address, grant or mapping permission comes from its output.
#![forbid(unsafe_code)]

const page_bytes: usize = 4096;
const policy_offset: usize = 0x1f40;
pub(super) const bindings: usize = 5;
const transfers: usize = bindings + 2;
pub(super) const offer_bytes: usize = 16 * transfers;
const address_bytes: usize = 8 * (2 + bindings);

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
    ) -> Result<Self, &'static str> {
        let policy = template
            .get(policy_offset..)
            .filter(|bytes| bytes.len() == address_bytes + offer_bytes)
            .ok_or("ny_plan_policy_size")?;
        let (addresses, expected) = policy.split_at(address_bytes);
        if expected != offer {
            return Err("ny_plan_policy_mismatch");
        }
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
            return Err("ny_plan_layout");
        }
        for i in 2..bindings + 2 {
            if !(peer..entry).contains(&word(i)) || (2..i).any(|j| word(j) == word(i)) {
                return Err("ny_plan_target");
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
                return Err("ny_plan_destination");
            }
            let bytes = match (i, source) {
                (0, 0) if end <= page_bytes => input,
                (last, 0) if last == transfers - 1 => input,
                (1..=bindings, 1)
                    if length == 8 && offset.is_multiple_of(8) && offset / 8 < bindings =>
                {
                    if core::mem::replace(&mut used[offset / 8], true) {
                        return Err("ny_plan_binding_reused");
                    }
                    &addresses[16..]
                }
                _ => return Err("ny_plan_source"),
            };
            spans[i] = span {
                start,
                source: bytes
                    .get(offset..offset + length)
                    .ok_or("ny_plan_source_extent")?,
            };
            cursor = if i == 0 { data_start } else { end };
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
// The final word separates binary data from the later one-byte reply.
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
            assert!(admitted::check(&template, base, peer, input, &offer).is_err());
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
    fn every_offered_byte_requires_independent_agreement() {
        let (template, mut offer) = fixture(cases);
        for i in 0..offer_bytes {
            offer[i] ^= 1;
            assert!(admitted::check(&template, base, peer, input, &offer).is_err());
            offer[i] ^= 1;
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
            assert!(admitted::check(&template, base, peer, input, &offer).is_err());
        }
        let (mut template, offer) = fixture(cases);
        assert!(admitted::check(&template[..size - 1], base, peer, input, &offer).is_err());
        assert!(admitted::check(&template, base, peer, &input[..7], &offer).is_err());
        for i in [64, 4160, 4203, policy_offset + 18] {
            template[i] ^= 1;
            assert!(admitted::check(&template, base, peer, input, &offer).is_err());
            template[i] ^= 1;
        }
    }
}
