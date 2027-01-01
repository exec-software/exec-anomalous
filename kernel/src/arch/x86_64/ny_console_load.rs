//! Receive whole console ELFs into a caller-owned lease. Only the reviewed
//! catalog supplies the Ny header and executable extent.
#![forbid(unsafe_code)]

use super::ny_vessel_layout::{page_size, vessel_layout};
use core::fmt::{self, Write};
use sha2::{Digest, Sha256};

pub(super) const max_input_bytes: usize = 65_536;
pub(super) const output_header_bytes: usize = 12;
const max_output_bytes: usize = 65_536;
const output_chunk_bytes: usize = 512;
const legacy_file_bytes: usize = 65_536;
const expanded_file_bytes: usize = 262_144;
const max_entries: usize = 8;
const rx_offset: usize = 4096;
const record_bytes: usize = 32 + 8 + 14 * 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum transfer {
    program,
    input,
    input_output,
}

pub(super) struct approved<'a> {
    pub(super) words: [u64; 14],
    pub(super) digest: [u8; 32],
    pub(super) file_bytes: usize,
    pub(super) rx: &'a [u8],
    pub(super) transfer: transfer,
}

fn metadata(record: &[u8; record_bytes]) -> (u64, [u64; 14]) {
    // The fixed record holds the digest, file length and fourteen header words.
    let (fields, _) = record[32..].as_chunks::<8>();
    let words = core::array::from_fn(|i| u64::from_le_bytes(fields[i + 1]));
    (u64::from_le_bytes(fields[0]), words)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct catalog_limits {
    pub(super) approved: usize,
    pub(super) max_file_bytes: usize,
}

pub(super) fn validate_catalog(catalog: &[u8]) -> Result<catalog_limits, &'static str> {
    let (records, tail) = catalog.as_chunks::<record_bytes>();
    if !tail.is_empty() || !(1..=max_entries).contains(&records.len()) {
        return Err("console_loader_catalog");
    }
    let mut max_file_bytes = legacy_file_bytes;
    for (i, record) in records.iter().enumerate() {
        let (file_bytes, words) = metadata(record);
        let layout = vessel_layout::from_magic(words[0])?;
        // The serial transfer must accommodate the largest approved layout.
        // Each record still obeys its own limit in a mixed catalog.
        let limit = if layout == vessel_layout::expanded {
            expanded_file_bytes
        } else {
            legacy_file_bytes
        };
        max_file_bytes = max_file_bytes.max(limit);
        if !(1..=layout.code_pages * page_size).contains(&words[1])
            || file_bytes > limit as u64
            || file_bytes < rx_offset as u64 + words[1]
        {
            return Err("console_loader_extent");
        }
        if records[..i].iter().any(|prior| prior[..32] == record[..32]) {
            return Err("console_loader_duplicate");
        }
    }
    Ok(catalog_limits {
        approved: records.len(),
        max_file_bytes,
    })
}

fn prefix(
    mut read: impl FnMut(&mut [u8]) -> Result<(), &'static str>,
) -> Result<([u8; 4], usize), &'static str> {
    let mut fields = [[0; 4]; 2];
    read(fields.as_flattened_mut())?;
    Ok((fields[0], u32::from_le_bytes(fields[1]) as usize))
}

pub(super) fn receive_count(
    read: impl FnMut(&mut [u8]) -> Result<(), &'static str>,
) -> Result<usize, &'static str> {
    let (magic, count) = prefix(read)?;
    if &magic != b"NYC1" {
        return Err("console_loader_frame");
    }
    if !(1..=max_entries).contains(&count) {
        return Err("console_loader_count");
    }
    Ok(count)
}

pub(super) fn receive<'a>(
    catalog: &[u8],
    buffer: &'a mut [u8],
    mut read: impl FnMut(&mut [u8]) -> Result<(), &'static str>,
) -> Result<approved<'a>, &'static str> {
    let limits = validate_catalog(catalog)?;
    let (magic, file_bytes) = prefix(&mut read)?;
    let transfer = match &magic {
        b"ELF1" => transfer::program,
        b"ELF2" => transfer::input,
        b"ELF3" => transfer::input_output,
        _ => return Err("console_loader_frame"),
    };
    if !(rx_offset + 1..=limits.max_file_bytes).contains(&file_bytes) || file_bytes > buffer.len() {
        return Err("console_loader_length");
    }
    let file = &mut buffer[..file_bytes];
    read(file)?;
    let mut trailer = [0; 4];
    read(&mut trailer)?;
    if &trailer != b"END1" {
        return Err("console_loader_trailer");
    }

    // Authenticate every file byte, including the ELF metadata and the tail
    // after RX. The next frame and unused lease capacity are outside the hash.
    let digest: [u8; 32] = Sha256::digest(&*file).into();
    let (records, _) = catalog.as_chunks::<record_bytes>();
    let record = records
        .iter()
        .find(|record| record[..32] == digest)
        .ok_or("console_loader_unapproved")?;
    let (length, words) = metadata(record);
    if length != file_bytes as u64 {
        return Err("console_loader_unapproved");
    }
    if transfer == transfer::input_output
        && vessel_layout::from_magic(words[0])? != vessel_layout::expanded
    {
        return Err("console_output_layout");
    }
    // validate_catalog checked this range against the matching file length.
    Ok(approved {
        words,
        digest,
        file_bytes,
        rx: &file[rx_offset..rx_offset + words[1] as usize],
        transfer,
    })
}

/// Data is an opaque, private copy for exactly this occurrence of an
/// already approved file. No path or host handle travels to the kernel.
pub(super) struct snapshot<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) digest: [u8; 32],
}

pub(super) fn receive_input<'a>(
    index: usize,
    recipient: &[u8; 32],
    buffer: &'a mut [u8],
    mut read: impl FnMut(&mut [u8]) -> Result<(), &'static str>,
) -> Result<snapshot<'a>, &'static str> {
    let (magic, length) = prefix(&mut read)?;
    if &magic != b"INP1" {
        return Err("console_input_frame");
    }
    if length > max_input_bytes || length > buffer.len() {
        return Err("console_input_length");
    }
    let mut binding = [0; 36];
    read(&mut binding)?;
    if binding[..4] != (index as u32).to_le_bytes() || binding[4..] != *recipient {
        return Err("console_input_recipient");
    }
    let mut digest = [0; 32];
    read(&mut digest)?;
    let bytes = &mut buffer[..length];
    if !bytes.is_empty() {
        read(bytes)?;
    }
    let mut trailer = [0; 4];
    read(&mut trailer)?;
    if &trailer != b"END1" {
        return Err("console_input_trailer");
    }
    if <[u8; 32]>::from(Sha256::digest(&*bytes)) != digest {
        return Err("console_input_digest");
    }
    Ok(snapshot { bytes, digest })
}

fn write_hex(out: &mut impl Write, bytes: &[u8]) -> fmt::Result {
    for byte in bytes {
        write!(out, "{byte:02x}")?;
    }
    Ok(())
}

pub(super) fn request_input(
    out: &mut impl Write,
    index: usize,
    file: &approved<'_>,
) -> fmt::Result {
    write!(
        out,
        r#"{{"schema":1,"event":"kernel.console_loader.input_requested","level":"info","index":{index},"max_bytes":{max_input_bytes}"#
    )?;
    if file.transfer == transfer::input_output {
        write!(out, r#","max_output_bytes":{max_output_bytes}"#)?;
    }
    out.write_str(r#","recipient":""#)?;
    write_hex(out, &file.digest)?;
    writeln!(out, r#""}}"#)
}

// Never interpret the original snapshot as a result from a silent application.
pub(super) fn validate_output_input(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.len() < output_header_bytes || bytes.starts_with(b"OUT1") {
        return Err("console_output_input");
    }
    Ok(())
}

/// The descriptor selects only bytes in the expanded state. Never follow an
/// application address, or include any of the adjacent arena or mailbox.
pub(super) fn output_range(
    descriptor: &[u8; output_header_bytes],
) -> Result<core::ops::Range<usize>, &'static str> {
    let (fields, _) = descriptor.as_chunks::<4>();
    if &fields[0] != b"OUT1" {
        return Err("console_output_descriptor");
    }
    let offset = u32::from_le_bytes(fields[1]) as usize;
    let length = u32::from_le_bytes(fields[2]) as usize;
    let state_bytes = (vessel_layout::expanded.state_pages * page_size) as usize;
    if length > max_output_bytes || offset >= state_bytes || length > state_bytes - offset {
        return Err("console_output_extent");
    }
    Ok(offset..offset + length)
}

pub(super) fn report_output(
    out: &mut impl Write,
    index: usize,
    recipient: &[u8; 32],
    bytes: &[u8],
) -> fmt::Result {
    for (number, chunk) in bytes.chunks(output_chunk_bytes).enumerate() {
        let offset = number * output_chunk_bytes;
        write!(
            out,
            r#"{{"schema":1,"event":"kernel.console_loader.output","level":"info","index":{index},"offset":{offset},"hex":""#
        )?;
        write_hex(out, chunk)?;
        writeln!(out, r#""}}"#)?;
    }
    write!(
        out,
        r#"{{"schema":1,"event":"kernel.console_loader.output_ready","level":"info","index":{index},"recipient":""#
    )?;
    write_hex(out, recipient)?;
    write!(out, r#"","bytes":{},"sha256":""#, bytes.len())?;
    write_hex(out, &Sha256::digest(bytes))?;
    writeln!(out, r#""}}"#)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    const file_size: usize = rx_offset + 12;
    const frame_size: usize = 8 + file_size + 4;

    fn frame(fill: u8) -> [u8; frame_size] {
        let mut bytes = [fill; frame_size];
        bytes[..4].copy_from_slice(b"ELF1");
        bytes[4..8].copy_from_slice(&(file_size as u32).to_le_bytes());
        bytes[8 + rx_offset..8 + rx_offset + 8].copy_from_slice(b"\0\xff\r\nEND1");
        bytes[8 + file_size..].copy_from_slice(b"END1");
        bytes
    }

    fn record(frame: &[u8; frame_size]) -> [u8; record_bytes] {
        approval(&frame[8..8 + file_size], 9)
    }

    fn approval(file: &[u8], rx_bytes: u64) -> [u8; record_bytes] {
        let mut entry = [0; record_bytes];
        entry[..32].copy_from_slice(&Sha256::digest(file));
        entry[32..40].copy_from_slice(&(file.len() as u64).to_le_bytes());
        entry[40..48].copy_from_slice(&0x4e59_5f56_4553_5331u64.to_le_bytes());
        entry[48..56].copy_from_slice(&rx_bytes.to_le_bytes());
        entry[144..].copy_from_slice(&u64::from(file[0]).to_le_bytes());
        entry
    }

    fn read(input: &mut &[u8], dest: &mut [u8]) -> Result<(), &'static str> {
        let (bytes, rest) = input.split_at_checked(dest.len()).ok_or("short_read")?;
        dest.copy_from_slice(bytes);
        *input = rest;
        Ok(())
    }

    #[test]
    fn consumes_one_frame_at_a_time_and_selects_the_matching_header() {
        let first = frame(17);
        let second = frame(42);
        let catalog = [record(&second), record(&first)];
        let mut stream = [0; 8 + 2 * frame_size];
        stream[..8].copy_from_slice(b"NYC1\x02\0\0\0");
        stream[8..8 + frame_size].copy_from_slice(&first);
        stream[8 + frame_size..].copy_from_slice(&second);
        let mut input = stream.as_slice();
        assert_eq!(receive_count(|dest| read(&mut input, dest)), Ok(2));
        let mut buffer = [0xa5; file_size + 1];
        for (fill, entry) in [(17, &catalog[1]), (42, &catalog[0])] {
            let image = receive(catalog.as_flattened(), &mut buffer, |dest| {
                read(&mut input, dest)
            })
            .unwrap();
            assert_eq!(image.transfer, transfer::program);
            assert_eq!(image.file_bytes, file_size);
            assert_eq!(image.digest, entry[..32]);
            assert_eq!(image.words[13], u64::from(fill));
            assert_eq!(&image.rx[..8], b"\0\xff\r\nEND1");
            assert_eq!(&image.rx[8..], &[fill]);
            assert_eq!(buffer[file_size], 0xa5);
        }
        assert!(input.is_empty());
    }

    #[test]
    fn accepts_exact_file_and_code_bounds() {
        let mut buffer = [0; legacy_file_bytes];
        let mut frame = [0x5a; legacy_file_bytes + 12];
        for (size, rx) in [(4097, 1), (12_288, 8192), (65_536, 8192)] {
            frame[..4].copy_from_slice(b"ELF1");
            frame[4..8].copy_from_slice(&(size as u32).to_le_bytes());
            frame[8 + size..12 + size].copy_from_slice(b"END1");
            let catalog = approval(&frame[8..8 + size], rx);
            let mut input = &frame[..12 + size];
            let image = receive(&catalog, &mut buffer, |dest| read(&mut input, dest)).unwrap();
            assert_eq!(image.rx, &frame[8 + rx_offset..8 + rx_offset + rx as usize]);
            assert!(input.is_empty());
        }
    }

    #[test]
    fn catalog_binds_the_code_budget_to_each_header() {
        let mut compact = record(&frame(17));
        compact[32..40].copy_from_slice(&65_536u64.to_le_bytes());
        let mut large = record(&frame(42));
        large[32..40].copy_from_slice(&65_536u64.to_le_bytes());
        large[40..48].copy_from_slice(&0x4e59_5f56_4553_5332u64.to_le_bytes());
        for size in [1u64, 8192, 8193, 32768] {
            large[48..56].copy_from_slice(&size.to_le_bytes());
            assert_eq!(
                validate_catalog([compact, large].as_flattened()),
                Ok(catalog_limits {
                    approved: 2,
                    max_file_bytes: legacy_file_bytes
                })
            );
        }
        compact[48..56].copy_from_slice(&8193u64.to_le_bytes());
        assert_eq!(validate_catalog(&compact), Err("console_loader_extent"));
        large[48..56].copy_from_slice(&32769u64.to_le_bytes());
        assert_eq!(validate_catalog(&large), Err("console_loader_extent"));
        large[40..48].fill(0);
        assert_eq!(
            validate_catalog(&large),
            Err("ny_vessel_header_magic_invalid")
        );
    }

    #[test]
    fn mixed_catalog_keeps_each_file_limit_and_accepts_the_last_expanded_byte() {
        let compact = record(&frame(1));
        let mut large = record(&frame(2));
        large[40..48].copy_from_slice(&0x4e59_5f56_4553_5332u64.to_le_bytes());
        let mut bytes = [0x5a; expanded_file_bytes + 12];
        bytes[..4].copy_from_slice(b"ELF2");
        bytes[4..8].copy_from_slice(&(expanded_file_bytes as u32).to_le_bytes());
        bytes[8 + expanded_file_bytes..].copy_from_slice(b"END1");
        let mut expanded = approval(&bytes[8..8 + expanded_file_bytes], 131_072);
        expanded[40..48].copy_from_slice(&0x4e59_5f56_4553_5333u64.to_le_bytes());
        let records = [expanded, large, compact];
        let catalog = records.as_flattened();
        assert_eq!(
            validate_catalog(catalog),
            Ok(catalog_limits {
                approved: 3,
                max_file_bytes: expanded_file_bytes
            })
        );

        let mut buffer = [0; expanded_file_bytes];
        let mut src = bytes.as_slice();
        let file = receive(catalog, &mut buffer, |part| read(&mut src, part)).unwrap();
        assert!(src.is_empty() && file.transfer == transfer::input);
        assert_eq!(file.rx.len(), 131_072);
        assert_eq!(file.file_bytes, expanded_file_bytes);
        assert_eq!(file.digest, expanded[..32]);

        // The same length must be refused before reading any body on an
        // older catalog, even when the caller provided a larger buffer.
        let mut src = bytes.as_slice();
        assert_eq!(
            receive(&compact, &mut buffer, |part| read(&mut src, part)).err(),
            Some("console_loader_length")
        );
        assert_eq!(src.len(), bytes.len() - 8);

        bytes[8 + expanded_file_bytes - 1] ^= 1;
        let mut src = bytes.as_slice();
        assert_eq!(
            receive(catalog, &mut buffer, |part| read(&mut src, part)).err(),
            Some("console_loader_unapproved")
        );
        for mut legacy in [compact, large] {
            legacy[32..40].copy_from_slice(&65_537u64.to_le_bytes());
            assert_eq!(
                validate_catalog([expanded, legacy].as_flattened()),
                Err("console_loader_extent")
            );
        }
        for (offset, value) in [(32, 262_145u64), (48, 131_073)] {
            let mut bad = expanded;
            bad[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
            assert_eq!(validate_catalog(&bad), Err("console_loader_extent"));
        }
        bytes[4..8].copy_from_slice(&262_145u32.to_le_bytes());
        let mut src = bytes.as_slice();
        assert_eq!(
            receive(catalog, &mut buffer, |part| read(&mut src, part)).err(),
            Some("console_loader_length")
        );
        assert_eq!(src.len(), bytes.len() - 8);
    }

    #[test]
    fn refuses_partial_duplicate_and_out_of_range_records() {
        let mut entries = core::array::from_fn::<_, 9, _>(|i| record(&frame(i as u8)));
        let catalog = entries.as_flattened();
        assert_eq!(
            validate_catalog(&catalog[..8 * record_bytes]),
            Ok(catalog_limits {
                approved: 8,
                max_file_bytes: legacy_file_bytes
            })
        );
        for n in [0, 1, record_bytes - 1, record_bytes + 1, catalog.len()] {
            assert_eq!(
                validate_catalog(&catalog[..n]),
                Err("console_loader_catalog")
            );
        }
        entries[7] = entries[0];
        entries[7][144] ^= 1;
        assert_eq!(
            validate_catalog(entries[..8].as_flattened()),
            Err("console_loader_duplicate")
        );
        for (offset, value) in [
            (32, 4104u64),
            (32, 65537),
            (32, u64::MAX),
            (48, 0),
            (48, 8193),
            (48, u64::MAX),
        ] {
            let mut bad = entries[0];
            bad[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
            assert_eq!(validate_catalog(&bad), Err("console_loader_extent"));
        }
    }

    #[test]
    fn refuses_invalid_counts_and_lengths_before_a_body_read() {
        for count in [0u32, 1, 8, 9, u32::MAX] {
            let mut header = *b"NYC1\0\0\0\0";
            header[4..].copy_from_slice(&count.to_le_bytes());
            let mut input = header.as_slice();
            let result = receive_count(|dest| read(&mut input, dest));
            match count {
                1 | 8 => assert_eq!(result, Ok(count as usize)),
                _ => assert_eq!(result, Err("console_loader_count")),
            }
        }
        let mut input = b"NYC2\x01\0\0\0".as_slice();
        assert_eq!(
            receive_count(|dest| read(&mut input, dest)),
            Err("console_loader_frame")
        );
        let catalog = record(&frame(1));
        let mut buffer = [0; legacy_file_bytes + 1];
        for length in [0u32, 4096, 65537, u32::MAX] {
            let mut header = *b"ELF1\0\0\0\0";
            header[4..].copy_from_slice(&length.to_le_bytes());
            let mut input = header.as_slice();
            assert_eq!(
                receive(&catalog, &mut buffer, |dest| read(&mut input, dest)).err(),
                Some("console_loader_length")
            );
        }
        let bytes = frame(1);
        let mut input = bytes.as_slice();
        assert_eq!(
            receive(&catalog, &mut buffer[..file_size - 1], |dest| read(
                &mut input, dest
            ))
            .err(),
            Some("console_loader_length")
        );
        assert_eq!(input, &bytes[8..]);
    }

    #[test]
    fn refuses_truncation_bad_framing_and_changes_outside_rx() {
        let mut bytes = frame(1);
        let mut entry = record(&bytes);
        let mut buffer = [0; file_size];
        let mut rejection = |catalog: &[u8], mut input: &[u8]| {
            receive(catalog, &mut buffer, |dest| read(&mut input, dest)).err()
        };
        for end in [
            0,
            3,
            7,
            8,
            9,
            frame_size - 5,
            frame_size - 4,
            frame_size - 1,
        ] {
            assert_eq!(rejection(&entry, &bytes[..end]), Some("short_read"));
        }
        for (index, error) in [
            (0, "console_loader_frame"),
            (8, "console_loader_unapproved"),
            (8 + rx_offset, "console_loader_unapproved"),
            (frame_size - 5, "console_loader_unapproved"),
            (frame_size - 1, "console_loader_trailer"),
        ] {
            bytes[index] ^= 1;
            assert_eq!(rejection(&entry, &bytes), Some(error));
            bytes[index] ^= 1;
        }
        entry[32..40].copy_from_slice(&(file_size as u64 + 1).to_le_bytes());
        assert_eq!(rejection(&entry, &bytes), Some("console_loader_unapproved"));
    }

    fn input_frame(data: &[u8], output: &mut [u8]) {
        output[..4].copy_from_slice(b"INP1");
        output[4..8].copy_from_slice(&(data.len() as u32).to_le_bytes());
        output[8..12].copy_from_slice(&2u32.to_le_bytes());
        output[12..44].fill(0xa1);
        output[44..76].copy_from_slice(&Sha256::digest(data));
        output[76..76 + data.len()].copy_from_slice(data);
        output[76 + data.len()..80 + data.len()].copy_from_slice(b"END1");
    }

    #[test]
    fn requests_input_for_a_complete_approved_second_format() {
        let mut frame = frame(17);
        let catalog = record(&frame);
        frame[..4].copy_from_slice(b"ELF2");
        let mut buffer = [0; file_size];
        let mut src = frame.as_slice();
        let file = receive(&catalog, &mut buffer, |part| read(&mut src, part)).unwrap();
        assert!(file.transfer == transfer::input && src.is_empty());
        frame[8] ^= 1;
        let mut src = frame.as_slice();
        assert_eq!(
            receive(&catalog, &mut buffer, |part| read(&mut src, part)).err(),
            Some("console_loader_unapproved")
        );
    }

    #[test]
    fn output_requests_bind_to_an_approved_expanded_file_only() {
        let mut file = frame(51);
        file[..4].copy_from_slice(b"ELF3");
        let compact = record(&file);
        let mut large = record(&frame(52));
        let mut expanded = record(&frame(53));
        large[40..48].copy_from_slice(&0x4e59_5f56_4553_5332u64.to_le_bytes());
        expanded[40..48].copy_from_slice(&0x4e59_5f56_4553_5333u64.to_le_bytes());
        let mut buffer = [0; file_size];
        let catalog = [compact, large, expanded];
        for (fill, reason) in [
            (51, "console_output_layout"),
            (52, "console_output_layout"),
            (54, "console_loader_unapproved"),
        ] {
            let mut file = frame(fill);
            file[..4].copy_from_slice(b"ELF3");
            let mut src = file.as_slice();
            assert_eq!(
                receive(catalog.as_flattened(), &mut buffer, |part| read(
                    &mut src, part
                ))
                .err(),
                Some(reason)
            );
        }

        let mut file = frame(53);
        for (prefix, kind, field) in [
            (b"ELF2", transfer::input, ""),
            (
                b"ELF3",
                transfer::input_output,
                r#","max_output_bytes":65536"#,
            ),
        ] {
            file[..4].copy_from_slice(prefix);
            let mut src = file.as_slice();
            let image = receive(catalog.as_flattened(), &mut buffer, |part| {
                read(&mut src, part)
            })
            .unwrap();
            assert!(src.is_empty());
            assert_eq!(image.transfer, kind);
            let mut out = std::string::String::new();
            request_input(&mut out, 8, &image).unwrap();
            let digest = Sha256::digest(&file[8..8 + file_size]);
            assert_eq!(
                out,
                std::format!(
                    "{{\"schema\":1,\"event\":\"kernel.console_loader.input_requested\",\"level\":\"info\",\"index\":8,\"max_bytes\":65536{field},\"recipient\":\"{digest:x}\"}}\n"
                )
            );
        }
    }

    #[test]
    fn output_cannot_replay_the_initial_snapshot_as_a_result() {
        for length in 0..output_header_bytes {
            assert_eq!(
                validate_output_input(&[0; 12][..length]),
                Err("console_output_input")
            );
        }
        assert_eq!(validate_output_input(&[0; 12]), Ok(()));
        let mut bytes = [0; max_input_bytes];
        bytes[..4].copy_from_slice(b"OUT1");
        assert_eq!(validate_output_input(&bytes), Err("console_output_input"));
        bytes[0] = 0xff;
        assert_eq!(validate_output_input(&bytes), Ok(()));
    }

    #[test]
    fn output_descriptor_bounds_every_byte_by_state_and_transfer_size() {
        fn descriptor(start: u32, length: u32) -> [u8; 12] {
            let mut bytes = [0; 12];
            bytes[..4].copy_from_slice(b"OUT1");
            bytes[4..8].copy_from_slice(&start.to_le_bytes());
            bytes[8..].copy_from_slice(&length.to_le_bytes());
            bytes
        }
        let end = 640 * 1024;
        for (start, length) in [(0, 0), (17, 513), (end - 1, 1), (end - 65536, 65536)] {
            assert_eq!(
                output_range(&descriptor(start, length)),
                Ok(start as usize..(start + length) as usize)
            );
        }
        assert_eq!(output_range(&[0; 12]), Err("console_output_descriptor"));
        for (start, length) in [
            (end - 65535, 65536),
            (0, 65537),
            (end, 0),
            (end, 1),
            (end - 1, 2),
            (u32::MAX, 2),
            (1, u32::MAX),
        ] {
            assert_eq!(
                output_range(&descriptor(start, length)),
                Err("console_output_extent")
            );
        }
    }

    #[test]
    fn output_records_preserve_binary_boundaries_and_commit_the_exact_result() {
        let bytes = core::array::from_fn::<_, max_output_bytes, _>(|i| i as u8);
        let recipient = [0xab; 32];
        for size in [0, 1, 511, 512, 513, 65536] {
            let mut out = std::string::String::new();
            report_output(&mut out, 5, &recipient, &bytes[..size]).unwrap();
            let mut rows = out.split_inclusive('\n');
            for offset in (0..size).step_by(512) {
                let mut hex = std::string::String::new();
                for byte in &bytes[offset..size.min(offset + 512)] {
                    write!(hex, "{byte:02x}").unwrap();
                }
                assert_eq!(
                    rows.next().unwrap(),
                    std::format!(
                        "{{\"schema\":1,\"event\":\"kernel.console_loader.output\",\"level\":\"info\",\"index\":5,\"offset\":{offset},\"hex\":\"{hex}\"}}\n"
                    )
                );
            }
            let digest = Sha256::digest(&bytes[..size]);
            let recipient_hex = "ab".repeat(32);
            assert_eq!(
                rows.next().unwrap(),
                std::format!(
                    "{{\"schema\":1,\"event\":\"kernel.console_loader.output_ready\",\"level\":\"info\",\"index\":5,\"recipient\":\"{recipient_hex}\",\"bytes\":{size},\"sha256\":\"{digest:x}\"}}\n"
                )
            );
            assert_eq!(rows.next(), None);
        }
    }

    #[test]
    fn input_accepts_empty_binary_and_exact_capacity_without_consuming_another_frame() {
        let full = [0x5a; max_input_bytes];
        let mut framed = [0; max_input_bytes + 81];
        let mut buffer = [0; max_input_bytes + 1];
        for data in [b"".as_slice(), b"\x00\xffEND1\n", full.as_slice()] {
            buffer.fill(0xb2);
            input_frame(data, &mut framed);
            let mut src = &framed[..data.len() + 81];
            let input =
                receive_input(2, &[0xa1; 32], &mut buffer, |part| read(&mut src, part)).unwrap();
            assert_eq!(input.bytes, data);
            assert_eq!(input.digest, <[u8; 32]>::from(Sha256::digest(data)));
            assert_eq!(buffer[data.len()], 0xb2);
            assert_eq!(src.len(), 1);
        }
    }

    #[test]
    fn input_rejects_truncation_excess_bad_recipient_body_and_trailer() {
        let mut frame = [0; 84];
        input_frame(b"test", &mut frame);
        let mut buffer = [0; 4];
        let mut reject = |mut src: &[u8]| {
            receive_input(2, &[0xa1; 32], &mut buffer, |part| read(&mut src, part)).err()
        };
        for end in 0..frame.len() {
            assert_eq!(reject(&frame[..end]), Some("short_read"));
        }
        for (byte, reason) in [
            (0, "console_input_frame"),
            (4, "console_input_length"),
            (8, "console_input_recipient"),
            (43, "console_input_recipient"),
            (60, "console_input_digest"),
            (79, "console_input_digest"),
            (83, "console_input_trailer"),
        ] {
            frame[byte] ^= 1;
            assert_eq!(reject(&frame), Some(reason));
            frame[byte] ^= 1;
        }
        for length in [65537u32, u32::MAX] {
            frame[4..8].copy_from_slice(&length.to_le_bytes());
            let mut src = &frame[..8];
            assert_eq!(
                receive_input(2, &[0xa1; 32], &mut [0; max_input_bytes + 1], |part| read(
                    &mut src, part
                ))
                .err(),
                Some("console_input_length")
            );
        }
    }
}
