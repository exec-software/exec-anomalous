//! Optional C entry arguments for the returning client. Firmware supplies
//! bytes only. Construct every pointer in the caller's private stack.
#![forbid(unsafe_code)]

use super::{darwin_mapping, darwin_stack_top, firmware_ports, fw_cfg};
use sha2::{Digest, Sha256};

const input_limit: usize = 512;
const vector_limit: usize = 8;
const header: usize = 8 + 32;
const wire_size: usize = header + input_limit;
const strings: usize = (vector_limit + 1) * 2 * 8;
const stack_bytes: usize = strings + input_limit;
const base: u64 = darwin_stack_top - darwin_mapping::darwin_stack_bytes;
const _: () = assert!(stack_bytes < super::page_size as usize);

/// Only the receipt survives task publication. The writable C vectors are
/// initial state, never a source of authority or of subsequent log fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct receipt {
    pub argc: usize,
    pub envc: usize,
    pub bytes: usize,
    pub digest: [u8; 32],
}

impl receipt {
    pub(crate) fn registers(self) -> [u64; 3] {
        [self.argc as u64, base, base + 8 * (self.argc as u64 + 1)]
    }
}

/// Keep observed caller frames clear of the vector and string storage.
pub(crate) fn accepts_stack(rsp: u64) -> bool {
    rsp >= base + stack_bytes as u64
}

pub(crate) struct launch {
    pub receipt: receipt,
    stack: [u8; stack_bytes],
}

impl launch {
    pub(crate) fn words(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.stack.chunks_exact(8).enumerate().map(|(i, chunk)| {
            (
                (8 * i) as u64,
                u64::from_le_bytes(chunk.try_into().unwrap()),
            )
        })
    }
}

fn name(entry: &[u8]) -> Result<&[u8], &'static str> {
    let Some(end) = entry.iter().position(|&b| b == b'=') else {
        return Err("darwin_process_name");
    };
    let key = &entry[..end];
    if key.is_empty()
        || key[0].is_ascii_digit()
        || !key.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
    {
        return Err("darwin_process_name");
    }
    Ok(key)
}

fn decode(wire: &[u8; wire_size]) -> Result<launch, &'static str> {
    let bytes = u64::from_le_bytes(wire[..8].try_into().unwrap()) as usize;
    if !(1..=input_limit).contains(&bytes) || wire[header + bytes..].iter().any(|&b| b != 0) {
        return Err("darwin_process_size");
    }
    let text = &wire[header..header + bytes];
    let digest: [u8; 32] = Sha256::digest(text).into();
    if digest != wire[8..header] {
        return Err("darwin_process_digest");
    }
    if !text.ends_with(b"\n") || !text.iter().all(|b| matches!(b, b' '..=b'~' | b'\n')) {
        return Err("darwin_process_text");
    }

    let (mut argc, mut envc) = (0, 0);
    let mut keys: [&[u8]; vector_limit] = [&[]; vector_limit];
    let mut stack = [0; stack_bytes];
    let mut next = strings;
    for line in text[..bytes - 1].split(|&b| b == b'\n') {
        let (index, value) = if let Some(arg) = line.strip_prefix(b"arg=") {
            if envc != 0 || argc == vector_limit || (argc == 0 && arg.is_empty()) {
                return Err("darwin_process_argument");
            }
            argc += 1;
            (argc - 1, arg)
        } else if let Some(entry) = line.strip_prefix(b"env=") {
            if argc == 0 || envc == vector_limit {
                return Err("darwin_process_environment");
            }
            let key = name(entry)?;
            if keys[..envc].contains(&key) {
                return Err("darwin_process_duplicate");
            }
            keys[envc] = key;
            envc += 1;
            // Leave a zero pointer after the final argument.
            (argc + envc, entry)
        } else {
            return Err("darwin_process_record");
        };
        let slot = index * 8;
        stack[slot..slot + 8].copy_from_slice(&(base + next as u64).to_le_bytes());
        // Each input record pays for its own NUL with its LF. Both vector
        // terminators and all unoccupied bytes stay zero.
        stack[next..next + value.len()].copy_from_slice(value);
        next += value.len() + 1;
    }
    Ok(launch {
        receipt: receipt {
            argc,
            envc,
            bytes,
            digest,
        },
        stack,
    })
}

/// A missing descriptor is the original launch. A present but unusable
/// descriptor must never silently select the no-input convention.
#[inline(never)]
pub(crate) fn read(
    ports: &mut impl firmware_ports,
    returning: bool,
) -> Result<Option<launch>, &'static str> {
    let mut wire = [0; wire_size];
    match fw_cfg::select_file(ports, wire_size as u64, b"opt/anomalous-darwin-process") {
        Err(fw_cfg::file_error::missing_entry) => return Ok(None),
        Err(_) => return Err("darwin_process_file"),
        Ok(()) if !returning => return Err("darwin_process_entry"),
        Ok(()) => ports.read_bytes(&mut wire),
    }
    decode(&wire).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(text: &[u8]) -> [u8; wire_size] {
        let mut data = [0; wire_size];
        data[..8].copy_from_slice(&(text.len() as u64).to_le_bytes());
        data[8..header].copy_from_slice(&Sha256::digest(text));
        data[header..header + text.len()].copy_from_slice(text);
        data
    }

    fn pointer(launch: &launch, slot: usize) -> u64 {
        launch.words().nth(slot).unwrap().1
    }

    #[test]
    fn c_vectors_have_guest_pointers_separate_sentinels_and_literal_bytes() {
        let text = b"arg=app\narg=\narg=  a=b \nenv=_0=\nenv=Path=a=b\nenv=PATH=c\n";
        let launch = decode(&wire(text)).unwrap();
        assert_eq!(launch.receipt.registers(), [3, base, base + 32]);
        assert_eq!(launch.receipt.envc, 3);
        assert_eq!(launch.receipt.bytes, text.len());
        assert_eq!(pointer(&launch, 3), 0);
        assert_eq!(pointer(&launch, 7), 0);
        let mut offset = strings;
        for (slot, bytes) in [
            (0, b"app\0".as_slice()),
            (1, b"\0"),
            (2, b"  a=b \0"),
            (4, b"_0=\0"),
            (5, b"Path=a=b\0"),
            (6, b"PATH=c\0"),
        ] {
            assert_eq!(pointer(&launch, slot), base + offset as u64);
            assert_eq!(&launch.stack[offset..offset + bytes.len()], bytes);
            offset += bytes.len();
        }
        assert!(launch.stack[offset..].iter().all(|&b| b == 0));
        assert!(!accepts_stack(base + stack_bytes as u64 - 8));
        assert!(accepts_stack(base + stack_bytes as u64 + 8));
    }

    #[test]
    fn maximum_size_and_full_vectors_stay_in_the_stack_prefix() {
        let mut text = [b'x'; input_limit];
        text[..4].copy_from_slice(b"arg=");
        text[input_limit - 1] = b'\n';
        let launch = decode(&wire(&text)).unwrap();
        assert_eq!(launch.receipt.registers(), [1, base, base + 16]);
        assert_eq!(launch.receipt.envc, 0);
        assert_eq!(pointer(&launch, 1), 0);
        assert_eq!(pointer(&launch, 2), 0);
        assert_eq!(launch.stack[strings + 507], 0);

        let full = b"arg=a\narg=b\narg=c\narg=d\narg=e\narg=f\narg=g\narg=h\n\
                     env=A=1\nenv=B=2\nenv=C=3\nenv=D=4\nenv=E=5\nenv=F=6\nenv=G=7\nenv=H=8\n";
        let launch = decode(&wire(full)).unwrap();
        assert_eq!(launch.receipt.registers(), [8, base, base + 72]);
        assert_eq!(launch.receipt.envc, 8);
        assert_eq!(pointer(&launch, 8), 0);
        assert_eq!(pointer(&launch, 16), base + strings as u64 + 16 + 7 * 4);
        assert_eq!(pointer(&launch, 17), 0);
    }

    #[test]
    fn malformed_records_never_become_an_empty_launch() {
        for text in [
            b"".as_slice(), b"arg=\n", b"arg=x", b"arg=x\r\n", b"arg=x\0y\n",
            b"arg=\x7f\n", b"arg=\x80\n", b"arg=x\n\n", b"arg=x\nbad=y\n",
            b"env=K=v\n", b"arg=x\nenv=K=v\narg=y\n", b"arg=x\nenv=K\n",
            b"arg=x\nenv==v\n", b"arg=x\nenv=1X=v\n", b"arg=x\nenv=a-b=v\n",
            b"arg=x\nenv=K=v\nenv=K=w\n",
            b"arg=a\narg=b\narg=c\narg=d\narg=e\narg=f\narg=g\narg=h\narg=i\n",
            b"arg=x\nenv=A=1\nenv=B=2\nenv=C=3\nenv=D=4\nenv=E=5\nenv=F=6\nenv=G=7\nenv=H=8\nenv=I=9\n",
        ] {
            assert!(decode(&wire(text)).is_err(), "{text:?}");
        }
    }

    #[test]
    fn require_bounded_length_matching_digest_and_zero_padding() {
        let valid = wire(b"arg=x\n");
        for length in [0, 513, u64::MAX] {
            let mut bad = valid;
            bad[..8].copy_from_slice(&length.to_le_bytes());
            assert_eq!(decode(&bad).err(), Some("darwin_process_size"));
        }
        for i in [8, header - 1, header + 4] {
            let mut bad = valid;
            bad[i] ^= 1;
            assert_eq!(decode(&bad).err(), Some("darwin_process_digest"));
        }
        let mut bad = valid;
        bad[wire_size - 1] = 1;
        assert_eq!(decode(&bad).err(), Some("darwin_process_size"));
    }

    #[test]
    fn only_an_absent_process_file_allows_a_legacy_launch() {
        struct directory {
            count: u32,
            size: u32,
            selector: u16,
            offset: usize,
        }
        impl firmware_ports for directory {
            fn select(&mut self, selector: u16) {
                self.selector = selector;
                self.offset = 0;
            }
            fn read_byte(&mut self) -> u8 {
                let i = self.offset;
                self.offset += 1;
                match self.selector {
                    0 => b"QEMU"[i],
                    1 => 1_u32.to_le_bytes()[i],
                    0x19 if i < 4 => self.count.to_be_bytes()[i],
                    0x19 => {
                        let mut entry = [0; 64];
                        let key = b"opt/anomalous-darwin-process";
                        entry[..4].copy_from_slice(&self.size.to_be_bytes());
                        entry[4..6].copy_from_slice(&0x20_u16.to_be_bytes());
                        entry[8..8 + key.len()].copy_from_slice(key);
                        entry[(i - 4) % 64]
                    }
                    _ => panic!("unexpected firmware read"),
                }
            }
            fn read_bytes(&mut self, bytes: &mut [u8]) {
                assert_eq!(self.selector, 0x20);
                bytes.copy_from_slice(&wire(b"arg=app\n"));
            }
        }
        let mut ports = directory {
            count: 0,
            size: wire_size as u32,
            selector: 0,
            offset: 0,
        };
        assert!(read(&mut ports, false).unwrap().is_none());
        assert!(read(&mut ports, true).unwrap().is_none());
        ports.count = 1;
        assert_eq!(read(&mut ports, false).err(), Some("darwin_process_entry"));
        let input = read(&mut ports, true).unwrap().unwrap();
        assert_eq!(input.receipt.registers(), [1, base, base + 16]);
        ports.count = 2;
        assert_eq!(read(&mut ports, true).err(), Some("darwin_process_file"));
        ports.count = 1;
        ports.size -= 1;
        assert_eq!(read(&mut ports, true).err(), Some("darwin_process_file"));
    }
}
