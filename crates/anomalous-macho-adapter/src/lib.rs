#![no_std]
#![forbid(unsafe_code)]
#![allow(non_camel_case_types, non_upper_case_globals)]

//! Bounded Mach-O 64 parsing for a userspace adapter, with no allocation or
//! authority.
//!
//! This accepts a thin, little-endian, 64-bit subset, not arbitrary Mach-O and
//! not a Darwin execution personality. The immutable result describes requested
//! file and virtual extents only. It owns no pages, authenticates no source,
//! grants no rights, and establishes neither instruction safety nor runtime
//! compatibility.
//!
//! The format is implemented from published headers and from measured
//! behaviour of real binaries. No Apple source is transcribed here and none is
//! present in this repository; see ADR 0240 and the project notice.

/// Darwin trap numbering and its carry-flag return contract. Separate from the
/// image geometry: a loader needs the geometry without the trap ABI.
#[cfg(feature = "darwin_trap")]
pub mod darwin_trap;

/// Universal archives, which hold one thin image per architecture. Kept
/// separate because a thin image never passes through it.
pub mod universal;

/// Identity a reviewer needs, kept apart from the geometry a loader needs.
pub mod identity;

pub const mh_magic_64: u32 = 0xfeed_facf;
pub const mh_cigam_64: u32 = 0xcffa_edfe;
pub const fat_magic: u32 = 0xcafe_babe;
pub const fat_cigam: u32 = 0xbeba_feca;
pub const fat_magic_64: u32 = 0xcafe_babf;
pub const fat_cigam_64: u32 = 0xbfba_feca;

pub const cpu_arch_abi64: u32 = 0x0100_0000;
pub const cpu_type_x86_64: u32 = cpu_arch_abi64 | 7;
pub const cpu_type_arm64: u32 = cpu_arch_abi64 | 12;

pub const mh_execute: u32 = 2;
pub const mh_dylib: u32 = 6;
pub const mh_dylinker: u32 = 7;
pub const mh_bundle: u32 = 8;

pub const mh_noundefs: u32 = 0x0000_0001;
pub const mh_dyldlink: u32 = 0x0000_0004;
pub const mh_twolevel: u32 = 0x0000_0080;
pub const mh_pie: u32 = 0x0020_0000;

pub const lc_req_dyld: u32 = 0x8000_0000;
pub const lc_segment_64: u32 = 0x19;
pub const lc_symtab: u32 = 0x02;
pub const lc_dysymtab: u32 = 0x0b;
pub const lc_unixthread: u32 = 0x05;
pub const lc_load_dylib: u32 = 0x0c;
pub const lc_id_dylib: u32 = 0x0d;
pub const lc_load_dylinker: u32 = 0x0e;
pub const lc_id_dylinker: u32 = 0x0f;
pub const lc_uuid: u32 = 0x1b;
pub const lc_function_starts: u32 = 0x26;
pub const lc_data_in_code: u32 = 0x29;
pub const lc_version_min_macosx: u32 = 0x24;
pub const lc_source_version: u32 = 0x2a;
pub const lc_build_version: u32 = 0x32;
pub const lc_main: u32 = lc_req_dyld | 0x28;
pub const lc_dyld_info_only: u32 = lc_req_dyld | 0x22;
pub const lc_dyld_exports_trie: u32 = lc_req_dyld | 0x33;
pub const lc_dyld_chained_fixups: u32 = lc_req_dyld | 0x34;

pub const vm_prot_none: u32 = 0;
pub const vm_prot_read: u32 = 1;
pub const vm_prot_write: u32 = 2;
pub const vm_prot_execute: u32 = 4;

/// `x86_THREAD_STATE64`, and its length in 32-bit words.
pub const x86_thread_state64: u32 = 4;
pub const x86_thread_state64_count: u32 = 42;

/// Register order within `x86_thread_state64`, in 64-bit words.
pub const thread_state_rsp: usize = 7;
pub const thread_state_rip: usize = 16;
pub const thread_state_rflags: usize = 17;

const header_bytes: usize = 32;
const segment_command_bytes: usize = 72;
const page_bytes: u64 = 4096;

/// The most segments one admitted image may declare. A stock Darwin program
/// uses five: `__PAGEZERO`, `__TEXT`, `__DATA_CONST`, `__DATA`, `__LINKEDIT`.
pub const segment_limit: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum error {
    /// Shorter than the structure its own fields describe.
    truncated,
    /// Not a 64-bit Mach-O at all.
    magic,
    /// A big-endian image. Reject rather than silently byte-swap.
    byte_order,
    /// A universal archive. The caller selects a slice; this reads one slice.
    fat_binary,
    /// Not the architecture this adapter admits.
    cpu_type(u32),
    file_type(u32),
    command_count,
    /// A load command whose size is unaligned, too small, or runs past the
    /// region the header reserved for commands.
    command_size,
    /// More segments than `segment_limit`.
    segment_count,
    /// Virtual or file extents that overflow, exceed the file, or declare less
    /// virtual room than file bytes.
    segment_geometry,
    /// Segments out of ascending virtual order, or overlapping.
    segment_order,
    /// Initial protection exceeding maximum protection.
    segment_protection,
    /// No entry point, or more than one.
    entry_missing,
    entry_duplicate,
    /// A thread state that is not the x86-64 flavour, or the wrong length.
    entry_state,
    /// An entry that no executable segment contains.
    entry_unmapped,
    /// A string field with no terminator inside its command.
    string_bounds,
    /// More libraries named than review evidence admits.
    dylib_count,
    /// Two commands claiming the same piece of identity.
    duplicate_identity,
}

pub(crate) fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, error> {
    let end = offset.checked_add(4).ok_or(error::truncated)?;
    let field = bytes.get(offset..end).ok_or(error::truncated)?;
    Ok(u32::from_le_bytes([field[0], field[1], field[2], field[3]]))
}

fn u64_at(bytes: &[u8], offset: usize) -> Result<u64, error> {
    let end = offset.checked_add(8).ok_or(error::truncated)?;
    let field = bytes.get(offset..end).ok_or(error::truncated)?;
    Ok(u64::from_le_bytes([
        field[0], field[1], field[2], field[3], field[4], field[5], field[6], field[7],
    ]))
}

/// One 16-byte, NUL-padded Mach-O name. Compared as bytes; a name never
/// authenticates an image or selects a policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct short_name {
    bytes: [u8; 16],
}

impl short_name {
    pub fn as_bytes(&self) -> &[u8] {
        let end = self
            .bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(self.bytes.len());
        &self.bytes[..end]
    }

    pub fn matches(&self, name: &str) -> bool {
        self.as_bytes() == name.as_bytes()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct segment {
    pub name: short_name,
    pub vm_address: u64,
    pub vm_size: u64,
    pub file_offset: u64,
    pub file_size: u64,
    pub max_protection: u32,
    pub initial_protection: u32,
    pub section_count: u32,
    pub flags: u32,
}

impl segment {
    pub fn readable(&self) -> bool {
        self.initial_protection & vm_prot_read != 0
    }

    pub fn writable(&self) -> bool {
        self.initial_protection & vm_prot_write != 0
    }

    pub fn executable(&self) -> bool {
        self.initial_protection & vm_prot_execute != 0
    }

    /// Bytes the loader must copy from the file.
    pub fn copied_bytes(&self) -> u64 {
        self.file_size
    }

    /// Bytes the loader must present as zero. Checked non-negative during
    /// admission, so the subtraction cannot wrap.
    pub fn zeroed_bytes(&self) -> u64 {
        self.vm_size - self.file_size
    }

    /// A pure reservation: no file bytes, and no access ever. `__PAGEZERO` is
    /// the canonical case — the range exists so that a null dereference
    /// faults, and nothing is ever written there. A loader reserves such a
    /// range; it must not try to zero it, which for `__PAGEZERO` would mean
    /// writing four gibibytes.
    pub fn reservation(&self) -> bool {
        self.initial_protection == vm_prot_none
            && self.max_protection == vm_prot_none
            && self.file_size == 0
    }

    pub fn contains_address(&self, address: u64) -> bool {
        address >= self.vm_address && address - self.vm_address < self.vm_size
    }
}

/// Where execution begins, as the image states it. `unix_thread` names a
/// virtual address directly; `main` names a file offset that only dyld can
/// resolve, because the load address is not known until it is chosen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum entry_point {
    unix_thread {
        instruction_pointer: u64,
        stack_pointer: u64,
    },
    main {
        file_offset: u64,
        stack_size: u64,
    },
}

/// An inert description of one admitted image. Nothing here is mapped,
/// relocated, resolved or executed.
#[derive(Clone, Copy, Debug)]
pub struct load_plan {
    segments: [segment; segment_limit],
    count: usize,
    entry: entry_point,
    file_type: u32,
    flags: u32,
    dylib_count: u32,
    has_dylinker: bool,
    has_chained_fixups: bool,
}

impl load_plan {
    pub fn segments(&self) -> &[segment] {
        &self.segments[..self.count]
    }

    pub fn entry(&self) -> entry_point {
        self.entry
    }

    pub fn file_type(&self) -> u32 {
        self.file_type
    }

    pub fn flags(&self) -> u32 {
        self.flags
    }

    /// Position independent. Darwin marks this in the header rather than, as
    /// ELF does, by the image type.
    pub fn position_independent(&self) -> bool {
        self.flags & mh_pie != 0
    }

    /// Declares a dynamic linker, so it cannot start without one.
    pub fn requires_dylinker(&self) -> bool {
        self.has_dylinker
    }

    /// Uses the chained-fixup encoding rather than the older dyld info
    /// opcodes. Recorded for review only; nothing here applies a fixup.
    pub fn chained_fixups(&self) -> bool {
        self.has_chained_fixups
    }

    pub fn dylib_count(&self) -> u32 {
        self.dylib_count
    }

    pub fn copied_bytes(&self) -> u64 {
        self.segments().iter().map(segment::copied_bytes).sum()
    }

    /// Bytes a loader must present as zero. Reservations are excluded: they
    /// are address space withheld, not memory to clear.
    pub fn zeroed_bytes(&self) -> u64 {
        self.segments()
            .iter()
            .filter(|s| !s.reservation())
            .map(segment::zeroed_bytes)
            .sum()
    }

    /// Address space the image asks to have withheld and never backed.
    pub fn reserved_bytes(&self) -> u64 {
        self.segments()
            .iter()
            .filter(|s| s.reservation())
            .map(|s| s.vm_size)
            .sum()
    }

    pub fn find_segment(&self, name: &str) -> Option<&segment> {
        self.segments().iter().find(|s| s.name.matches(name))
    }

    /// The lowest address the image asks for above `__PAGEZERO`, and the
    /// highest. Reported for review; it reserves nothing.
    pub fn virtual_span(&self) -> Option<(u64, u64)> {
        let mapped = || self.segments().iter().filter(|s| !s.reservation());
        let low = mapped().map(|s| s.vm_address).min()?;
        let high = mapped().map(|s| s.vm_address + s.vm_size).max()?;
        Some((low, high))
    }
}

/// One load command, bounded to its own declared size.
#[derive(Clone, Copy, Debug)]
pub struct command<'a> {
    pub kind: u32,
    pub bytes: &'a [u8],
}

impl<'a> command<'a> {
    /// Read a `lc_str`: a 32-bit offset from the start of this command to a
    /// NUL-terminated name inside it.
    pub fn string(&self, offset_field: usize) -> Result<&'a [u8], error> {
        let start = u32_at(self.bytes, offset_field)? as usize;
        let tail = self.bytes.get(start..).ok_or(error::string_bounds)?;
        let end = tail
            .iter()
            .position(|byte| *byte == 0)
            .ok_or(error::string_bounds)?;
        Ok(&tail[..end])
    }
}

/// Walks the load commands of one thin image without copying them.
#[derive(Clone, Copy, Debug)]
pub struct commands<'a> {
    bytes: &'a [u8],
    offset: usize,
    end: usize,
    remaining: u32,
}

impl<'a> Iterator for commands<'a> {
    type Item = Result<command<'a>, error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        let kind = match u32_at(self.bytes, self.offset) {
            Ok(value) => value,
            Err(e) => return Some(Err(e)),
        };
        let size = match u32_at(self.bytes, self.offset + 4) {
            Ok(value) => value as usize,
            Err(e) => return Some(Err(e)),
        };
        if size < 8 || !size.is_multiple_of(8) {
            return Some(Err(error::command_size));
        }
        let Some(stop) = self.offset.checked_add(size) else {
            return Some(Err(error::command_size));
        };
        if stop > self.end {
            return Some(Err(error::command_size));
        }
        let bytes = &self.bytes[self.offset..stop];
        self.offset = stop;
        Some(Ok(command { kind, bytes }))
    }
}

/// A thin, little-endian 64-bit Mach-O header, validated against the file it
/// came from. Holding one proves the commands lie inside the file; it proves
/// nothing about their contents.
#[derive(Clone, Copy, Debug)]
pub struct image<'a> {
    bytes: &'a [u8],
    cpu_type: u32,
    cpu_subtype: u32,
    file_type: u32,
    command_count: u32,
    command_bytes: u32,
    flags: u32,
}

impl<'a> image<'a> {
    /// Read the header only. The caller chooses which architecture and file
    /// types to admit; a universal archive is refused by name so the caller
    /// knows to select a slice rather than to treat the file as damaged.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, error> {
        match u32_at(bytes, 0)? {
            m if m == mh_magic_64 => {}
            m if m == mh_cigam_64 => return Err(error::byte_order),
            m if m == fat_magic || m == fat_cigam || m == fat_magic_64 || m == fat_cigam_64 => {
                return Err(error::fat_binary);
            }
            _ => return Err(error::magic),
        }
        let command_count = u32_at(bytes, 16)?;
        let command_bytes = u32_at(bytes, 20)?;
        if command_count == 0 {
            return Err(error::command_count);
        }
        let end = header_bytes
            .checked_add(command_bytes as usize)
            .ok_or(error::command_size)?;
        if end > bytes.len() {
            return Err(error::truncated);
        }
        // Every command carries at least a kind and a size.
        if (command_count as u64) * 8 > command_bytes as u64 {
            return Err(error::command_count);
        }
        Ok(Self {
            bytes,
            cpu_type: u32_at(bytes, 4)?,
            cpu_subtype: u32_at(bytes, 8)?,
            file_type: u32_at(bytes, 12)?,
            command_count,
            command_bytes,
            flags: u32_at(bytes, 24)?,
        })
    }

    pub fn cpu_type(&self) -> u32 {
        self.cpu_type
    }

    pub fn cpu_subtype(&self) -> u32 {
        self.cpu_subtype
    }

    pub fn file_type(&self) -> u32 {
        self.file_type
    }

    pub fn flags(&self) -> u32 {
        self.flags
    }

    pub fn commands(&self) -> commands<'a> {
        commands {
            bytes: self.bytes,
            offset: header_bytes,
            end: header_bytes + self.command_bytes as usize,
            remaining: self.command_count,
        }
    }
}

/// Admit one x86-64 program or dynamic linker and describe what loading it
/// would require. Rejects anything whose geometry is not self-consistent with
/// the file in hand. Admission is not permission: nothing is mapped here.
pub fn inspect(bytes: &[u8]) -> Result<load_plan, error> {
    let image = image::parse(bytes)?;
    if image.cpu_type() != cpu_type_x86_64 {
        return Err(error::cpu_type(image.cpu_type()));
    }
    if !matches!(image.file_type(), t if t == mh_execute || t == mh_dylinker) {
        return Err(error::file_type(image.file_type()));
    }

    let mut segments = [segment::default(); segment_limit];
    let mut count = 0usize;
    let mut entry: Option<entry_point> = None;
    let mut dylib_count = 0u32;
    let mut has_dylinker = false;
    let mut has_chained_fixups = false;

    for next in image.commands() {
        let command = next?;
        match command.kind {
            k if k == lc_segment_64 => {
                if command.bytes.len() < segment_command_bytes {
                    return Err(error::command_size);
                }
                if count == segment_limit {
                    return Err(error::segment_count);
                }
                let mut name = [0u8; 16];
                name.copy_from_slice(&command.bytes[8..24]);
                let entry_segment = segment {
                    name: short_name { bytes: name },
                    vm_address: u64_at(command.bytes, 24)?,
                    vm_size: u64_at(command.bytes, 32)?,
                    file_offset: u64_at(command.bytes, 40)?,
                    file_size: u64_at(command.bytes, 48)?,
                    max_protection: u32_at(command.bytes, 56)?,
                    initial_protection: u32_at(command.bytes, 60)?,
                    section_count: u32_at(command.bytes, 64)?,
                    flags: u32_at(command.bytes, 68)?,
                };
                check_segment(&entry_segment, bytes.len())?;
                if count > 0 {
                    let previous = &segments[count - 1];
                    let previous_end = previous
                        .vm_address
                        .checked_add(previous.vm_size)
                        .ok_or(error::segment_geometry)?;
                    if entry_segment.vm_address < previous_end {
                        return Err(error::segment_order);
                    }
                }
                segments[count] = entry_segment;
                count += 1;
            }
            k if k == lc_unixthread => {
                if entry.is_some() {
                    return Err(error::entry_duplicate);
                }
                entry = Some(thread_entry(&command)?);
            }
            k if k == lc_main => {
                if entry.is_some() {
                    return Err(error::entry_duplicate);
                }
                if command.bytes.len() < 24 {
                    return Err(error::command_size);
                }
                entry = Some(entry_point::main {
                    file_offset: u64_at(command.bytes, 8)?,
                    stack_size: u64_at(command.bytes, 16)?,
                });
            }
            k if k == lc_load_dylib => {
                if command.bytes.len() < 24 {
                    return Err(error::command_size);
                }
                command.string(8)?;
                dylib_count += 1;
            }
            k if k == lc_load_dylinker => {
                if command.bytes.len() < 12 {
                    return Err(error::command_size);
                }
                command.string(8)?;
                has_dylinker = true;
            }
            k if k == lc_dyld_chained_fixups => has_chained_fixups = true,
            _ => {}
        }
    }

    let entry = entry.ok_or(error::entry_missing)?;
    if let entry_point::unix_thread {
        instruction_pointer,
        ..
    } = entry
    {
        let mapped = segments[..count]
            .iter()
            .any(|s| s.executable() && s.contains_address(instruction_pointer));
        if !mapped {
            return Err(error::entry_unmapped);
        }
    }
    if let entry_point::main { file_offset, .. } = entry
        && file_offset >= bytes.len() as u64
    {
        return Err(error::entry_unmapped);
    }

    Ok(load_plan {
        segments,
        count,
        entry,
        file_type: image.file_type(),
        flags: image.flags(),
        dylib_count,
        has_dylinker,
        has_chained_fixups,
    })
}

fn check_segment(entry: &segment, file_bytes: usize) -> Result<(), error> {
    if entry.vm_size < entry.file_size {
        return Err(error::segment_geometry);
    }
    if !entry.vm_address.is_multiple_of(page_bytes) {
        return Err(error::segment_geometry);
    }
    entry
        .vm_address
        .checked_add(entry.vm_size)
        .ok_or(error::segment_geometry)?;
    let file_end = entry
        .file_offset
        .checked_add(entry.file_size)
        .ok_or(error::segment_geometry)?;
    if file_end > file_bytes as u64 {
        return Err(error::segment_geometry);
    }
    if entry.initial_protection & !entry.max_protection != 0 {
        return Err(error::segment_protection);
    }
    Ok(())
}

fn thread_entry(command: &command<'_>) -> Result<entry_point, error> {
    if command.bytes.len() < 16 {
        return Err(error::command_size);
    }
    if u32_at(command.bytes, 8)? != x86_thread_state64 {
        return Err(error::entry_state);
    }
    if u32_at(command.bytes, 12)? != x86_thread_state64_count {
        return Err(error::entry_state);
    }
    let state = 16;
    let needed = state + x86_thread_state64_count as usize * 4;
    if command.bytes.len() < needed {
        return Err(error::command_size);
    }
    Ok(entry_point::unix_thread {
        instruction_pointer: u64_at(command.bytes, state + thread_state_rip * 8)?,
        stack_pointer: u64_at(command.bytes, state + thread_state_rsp * 8)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const pagezero: usize = 32;
    const text: usize = 104;
    const unixthread: usize = 176;
    const command_region: u32 = 72 + 72 + 184;
    const text_base: u64 = 0x1_0000_0000;

    fn word(bytes: &mut [u8], at: usize, value: u64) {
        bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn half(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    /// Admission must refuse this, and the reason is part of the test.
    fn refuses(bytes: &[u8]) -> error {
        inspect(bytes).unwrap_err()
    }

    /// A synthetic thin x86-64 program: a reserved null page, one read-execute
    /// segment with trailing zero fill, and a thread state naming an entry
    /// inside it. Deliberately minimal; it is a parser fixture, not a program.
    fn sample() -> [u8; 1024] {
        let mut bytes = [0u8; 1024];
        half(&mut bytes, 0, mh_magic_64);
        half(&mut bytes, 4, cpu_type_x86_64);
        half(&mut bytes, 8, 3);
        half(&mut bytes, 12, mh_execute);
        half(&mut bytes, 16, 3);
        half(&mut bytes, 20, command_region);
        half(&mut bytes, 24, mh_noundefs);

        half(&mut bytes, pagezero, lc_segment_64);
        half(&mut bytes, pagezero + 4, 72);
        bytes[pagezero + 8..pagezero + 18].copy_from_slice(b"__PAGEZERO");
        word(&mut bytes, pagezero + 32, text_base);

        half(&mut bytes, text, lc_segment_64);
        half(&mut bytes, text + 4, 72);
        bytes[text + 8..text + 14].copy_from_slice(b"__TEXT");
        word(&mut bytes, text + 24, text_base);
        word(&mut bytes, text + 32, 0x1000);
        word(&mut bytes, text + 40, 0);
        word(&mut bytes, text + 48, 0x400);
        half(&mut bytes, text + 56, vm_prot_read | vm_prot_execute);
        half(&mut bytes, text + 60, vm_prot_read | vm_prot_execute);

        half(&mut bytes, unixthread, lc_unixthread);
        half(&mut bytes, unixthread + 4, 184);
        half(&mut bytes, unixthread + 8, x86_thread_state64);
        half(&mut bytes, unixthread + 12, x86_thread_state64_count);
        word(
            &mut bytes,
            unixthread + 16 + thread_state_rip * 8,
            text_base + 0x100,
        );
        word(
            &mut bytes,
            unixthread + 16 + thread_state_rsp * 8,
            0x7fff_0000_0000,
        );
        bytes
    }

    #[test]
    fn thin_program_reports_segments_entry_and_byte_accounting() {
        let plan = inspect(&sample()).unwrap();
        assert_eq!(plan.segments().len(), 2);
        assert!(plan.find_segment("__PAGEZERO").unwrap().initial_protection == vm_prot_none);
        let text_segment = plan.find_segment("__TEXT").unwrap();
        assert!(text_segment.executable() && !text_segment.writable());
        // 0x400 bytes come from the file; the rest of the page is zero fill.
        assert_eq!(plan.copied_bytes(), 0x400);
        assert_eq!(plan.zeroed_bytes(), 0x1000 - 0x400);
        // __PAGEZERO is withheld address space, not memory to clear. Counting
        // it as zero fill would ask a loader to write four gibibytes.
        assert_eq!(plan.reserved_bytes(), text_base);
        assert!(plan.segments()[0].reservation() && !plan.segments()[1].reservation());
        assert_eq!(
            plan.entry(),
            entry_point::unix_thread {
                instruction_pointer: text_base + 0x100,
                stack_pointer: 0x7fff_0000_0000,
            }
        );
        // __PAGEZERO reserves nothing and is excluded from the live span.
        assert_eq!(plan.virtual_span(), Some((text_base, text_base + 0x1000)));
        assert!(!plan.requires_dylinker() && plan.dylib_count() == 0);
    }

    #[test]
    fn universal_archive_is_refused_by_name_not_as_damage() {
        for magic in [fat_magic, fat_cigam, fat_magic_64, fat_cigam_64] {
            let mut bytes = sample();
            half(&mut bytes, 0, magic);
            assert_eq!(refuses(&bytes), error::fat_binary);
        }
    }

    #[test]
    fn big_endian_image_is_refused_rather_than_byte_swapped() {
        let mut bytes = sample();
        half(&mut bytes, 0, mh_cigam_64);
        assert_eq!(refuses(&bytes), error::byte_order);
    }

    #[test]
    fn another_architecture_is_refused_and_names_its_cpu_type() {
        let mut bytes = sample();
        half(&mut bytes, 4, cpu_type_arm64);
        assert_eq!(refuses(&bytes), error::cpu_type(cpu_type_arm64));
    }

    #[test]
    fn only_a_program_or_a_dynamic_linker_is_admitted() {
        for kind in [mh_dylib, mh_bundle, 0] {
            let mut bytes = sample();
            half(&mut bytes, 12, kind);
            assert_eq!(refuses(&bytes), error::file_type(kind));
        }
        let mut linker = sample();
        half(&mut linker, 12, mh_dylinker);
        assert!(inspect(&linker).is_ok());
    }

    #[test]
    fn initial_protection_may_not_exceed_maximum() {
        let mut bytes = sample();
        half(
            &mut bytes,
            text + 60,
            vm_prot_read | vm_prot_write | vm_prot_execute,
        );
        assert_eq!(refuses(&bytes), error::segment_protection);
    }

    #[test]
    fn virtual_room_may_not_be_less_than_the_file_bytes() {
        let mut bytes = sample();
        word(&mut bytes, text + 32, 0x100);
        assert_eq!(refuses(&bytes), error::segment_geometry);
    }

    #[test]
    fn file_extent_may_not_reach_past_the_file() {
        let mut bytes = sample();
        word(&mut bytes, text + 48, 0x4000);
        word(&mut bytes, text + 32, 0x4000);
        assert_eq!(refuses(&bytes), error::segment_geometry);
    }

    #[test]
    fn segment_extents_may_not_overflow() {
        let mut bytes = sample();
        word(&mut bytes, text + 24, u64::MAX - 0xfff);
        word(&mut bytes, text + 32, 0x2000);
        assert_eq!(refuses(&bytes), error::segment_geometry);
    }

    #[test]
    fn segments_must_ascend_without_overlapping() {
        let mut bytes = sample();
        // Place __TEXT back inside the reserved null page.
        word(&mut bytes, pagezero + 32, text_base + 0x2000);
        assert_eq!(refuses(&bytes), error::segment_order);
    }

    #[test]
    fn an_unaligned_segment_address_is_refused() {
        let mut bytes = sample();
        word(&mut bytes, text + 24, text_base + 1);
        assert_eq!(refuses(&bytes), error::segment_geometry);
    }

    #[test]
    fn an_entry_outside_every_executable_segment_is_refused() {
        let mut bytes = sample();
        // Inside __PAGEZERO, which is mapped but not executable.
        word(&mut bytes, unixthread + 16 + thread_state_rip * 8, 0x800);
        assert_eq!(refuses(&bytes), error::entry_unmapped);
    }

    #[test]
    fn an_entry_in_a_segment_that_is_not_executable_is_refused() {
        let mut bytes = sample();
        half(&mut bytes, text + 56, vm_prot_read | vm_prot_write);
        half(&mut bytes, text + 60, vm_prot_read | vm_prot_write);
        assert_eq!(refuses(&bytes), error::entry_unmapped);
    }

    #[test]
    fn thread_state_must_be_the_x86_64_flavour_and_length() {
        let mut wrong_flavour = sample();
        half(&mut wrong_flavour, unixthread + 8, 1);
        assert_eq!(refuses(&wrong_flavour), error::entry_state);
        let mut wrong_length = sample();
        half(&mut wrong_length, unixthread + 12, 16);
        assert_eq!(refuses(&wrong_length), error::entry_state);
    }

    #[test]
    fn an_image_without_an_entry_point_is_refused() {
        let mut bytes = sample();
        half(&mut bytes, unixthread, lc_uuid);
        assert_eq!(refuses(&bytes), error::entry_missing);
    }

    #[test]
    fn two_entry_points_are_refused() {
        let mut bytes = sample();
        // Replace the reserved null page with a second entry declaration.
        half(&mut bytes, pagezero, lc_main);
        half(&mut bytes, pagezero + 4, 72);
        word(&mut bytes, pagezero + 8, 0x100);
        assert_eq!(refuses(&bytes), error::entry_duplicate);
    }

    #[test]
    fn a_command_running_past_its_region_is_refused() {
        let mut bytes = sample();
        half(&mut bytes, unixthread + 4, 1024);
        assert_eq!(refuses(&bytes), error::command_size);
    }

    #[test]
    fn an_unaligned_or_empty_command_size_is_refused() {
        for size in [0, 4, 9, 70] {
            let mut bytes = sample();
            half(&mut bytes, unixthread + 4, size);
            assert_eq!(refuses(&bytes), error::command_size);
        }
    }

    #[test]
    fn a_header_promising_more_commands_than_it_reserved_room_for_is_refused() {
        let mut bytes = sample();
        half(&mut bytes, 16, 64);
        assert_eq!(refuses(&bytes), error::command_count);
    }

    #[test]
    fn a_command_region_past_the_end_of_the_file_is_refused() {
        let mut bytes = sample();
        half(&mut bytes, 20, 4096);
        assert_eq!(refuses(&bytes), error::truncated);
    }

    #[test]
    fn a_file_shorter_than_a_header_is_refused() {
        assert_eq!(refuses(&[0u8; 4]), error::magic);
        assert_eq!(refuses(&[]), error::truncated);
    }

    #[test]
    fn a_dylinker_name_must_terminate_inside_its_command() {
        let mut bytes = sample();
        half(&mut bytes, pagezero, lc_load_dylinker);
        half(&mut bytes, pagezero + 4, 72);
        half(&mut bytes, pagezero + 8, 12);
        // Fill the remainder with a name that never terminates.
        for byte in &mut bytes[pagezero + 12..pagezero + 72] {
            *byte = b'A';
        }
        assert_eq!(refuses(&bytes), error::string_bounds);
    }

    #[test]
    fn a_dylinker_and_its_libraries_are_recorded_without_being_resolved() {
        let mut bytes = sample();
        half(&mut bytes, pagezero, lc_load_dylinker);
        half(&mut bytes, pagezero + 4, 72);
        half(&mut bytes, pagezero + 8, 12);
        bytes[pagezero + 12..pagezero + 25].copy_from_slice(b"/usr/lib/dyld");
        let plan = inspect(&bytes).unwrap();
        assert!(plan.requires_dylinker());
        // The reserved null page is gone, so only __TEXT remains.
        assert_eq!(plan.segments().len(), 1);
    }

    #[test]
    fn a_short_name_stops_at_its_terminator() {
        let plan = inspect(&sample()).unwrap();
        let name = plan.segments()[1].name;
        assert_eq!(name.as_bytes(), b"__TEXT");
        assert!(name.matches("__TEXT") && !name.matches("__TEXT\0"));
    }
}
