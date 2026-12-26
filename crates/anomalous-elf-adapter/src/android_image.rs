//! Inert review of one Android x86-64 NDK program and its Bionic dependencies.
//! The caller selects each role. Names and notes never authenticate an image.
use crate::linux_image::{elf_type, image_role, load_plan, pt_interp, pt_note};

pub const interpreter: &str = "/system/bin/linker64";
pub const api_level: u32 = 35;
const df_1_pie: u64 = 0x0800_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum role {
    program,
    linker,
    libc,
    libdl,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum error {
    image_role,
    interpreter,
    note,
    api_level(u32),
    dynamic,
    string_table,
    dependency,
    search_policy,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct identity<'a> {
    pub ndk: &'a str,
    pub build: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct facts<'a> {
    pub ident: Option<identity<'a>>,
    pub soname: Option<&'a str>,
    needed: [&'a str; 2],
    count: usize,
}

impl<'a> facts<'a> {
    pub fn needed(&self) -> &[&'a str] {
        &self.needed[..self.count]
    }
}

/// Allow either DT_NEEDED order and preserve the actual order for review.
/// No filesystem search, symbol resolution, relocation or execution.
pub fn inspect(plan: load_plan<'_>, kind: role) -> Result<facts<'_>, error> {
    let (expected_role, name, needed): (_, _, &[&str]) = match kind {
        role::program => (image_role::executable, None, &["libc.so", "libdl.so"]),
        role::linker => (image_role::executable, Some("ld-android.so"), &[]),
        role::libc => (
            image_role::shared_object,
            Some("libc.so"),
            &["ld-android.so", "libdl.so"],
        ),
        role::libdl => (
            image_role::shared_object,
            Some("libdl.so"),
            &["ld-android.so"],
        ),
    };
    if plan.elf_type() != elf_type::shared
        || plan.role() != expected_role
        || plan.phdr_address().is_none()
    {
        return Err(error::image_role);
    }
    let ident = if kind == role::program {
        if plan.interp() != Some(interpreter.as_bytes()) {
            return Err(error::interpreter);
        }
        let h = plan.image().header(pt_interp).ok_or(error::interpreter)?;
        if file_offset(plan, h.virtual_address, h.file_size) != Some(h.file_offset) {
            return Err(error::interpreter);
        }
        Some(ndk_identity(plan)?)
    } else {
        if plan.interp().is_some() {
            return Err(error::interpreter);
        }
        None
    };
    let tags = dynamic_tags::parse(plan.dynamic().ok_or(error::dynamic)?.bytes())?;
    if (tags.flags.unwrap_or(0) & df_1_pie != 0) != (kind == role::program) {
        return Err(error::image_role);
    }
    let strings = tags.strings(plan)?;
    let mut result = facts {
        ident,
        soname: tags.soname.map(|i| string_at(strings, i)).transpose()?,
        needed: [""; 2],
        count: tags.count,
    };
    for (item, offset) in result.needed[..tags.count].iter_mut().zip(tags.needed) {
        *item = string_at(strings, offset)?;
    }
    if name != result.soname
        || needed.len() != result.count
        || !needed.iter().all(|n| result.needed().contains(n))
    {
        return Err(error::dependency);
    }
    Ok(result)
}

// Dynamic pointers are unrelocated virtual addresses. Restrict every span to
// a single initialized LOAD, excluding page slack and the zero-filled tail.
fn file_offset(plan: load_plan<'_>, address: u64, size: u64) -> Option<u64> {
    plan.loads().find_map(|load| {
        let h = load.header();
        let offset = address.checked_sub(h.virtual_address)?;
        (offset.checked_add(size)? <= h.file_size).then(|| h.file_offset + offset)
    })
}

fn ndk_identity(plan: load_plan<'_>) -> Result<identity<'_>, error> {
    let mut remaining = 16_384usize;
    let mut result = None;
    for (i, h) in plan
        .program_headers()
        .enumerate()
        .filter(|(_, h)| h.kind == pt_note)
    {
        let mut bytes = plan.image().header_bytes(i).ok_or(error::note)?;
        remaining = remaining.checked_sub(bytes.len()).ok_or(error::note)?;
        if h.alignment != 4
            || h.memory_size != h.file_size
            || file_offset(plan, h.virtual_address, h.file_size) != Some(h.file_offset)
        {
            return Err(error::note);
        }
        while !bytes.is_empty() {
            let (header, rest) = bytes.split_at_checked(12).ok_or(error::note)?;
            let word = |n: usize| u32::from_le_bytes(header[n..n + 4].try_into().unwrap());
            let (owner, rest) = note_field(rest, word(0))?;
            let (description, rest) = note_field(rest, word(4))?;
            bytes = rest;
            if owner == b"Android\0" && word(8) == 1 {
                if result.is_some() {
                    return Err(error::note);
                }
                result = Some(parse_ident(description)?);
            }
        }
    }
    result.ok_or(error::note)
}

fn note_field(bytes: &[u8], len: u32) -> Result<(&[u8], &[u8]), error> {
    let size = usize::try_from(len).map_err(|_| error::note)?;
    let padded = size.checked_next_multiple_of(4).ok_or(error::note)?;
    let (field, remaining) = bytes.split_at_checked(padded).ok_or(error::note)?;
    Ok((&field[..size], remaining))
}

fn parse_ident(bytes: &[u8]) -> Result<identity<'_>, error> {
    if bytes.len() != 132 {
        return Err(error::note);
    }
    let api = u32::from_le_bytes(bytes[..4].try_into().unwrap());
    if api != api_level {
        return Err(error::api_level(api));
    }
    fn label(bytes: &[u8]) -> Result<&str, error> {
        let len = bytes.iter().position(|b| *b == 0).ok_or(error::note)?;
        if len == 0
            || !bytes[..len].iter().all(u8::is_ascii_graphic)
            || bytes[len..].iter().any(|b| *b != 0)
        {
            return Err(error::note);
        }
        core::str::from_utf8(&bytes[..len]).map_err(|_| error::note)
    }
    Ok(identity {
        ndk: label(&bytes[4..68])?,
        build: label(&bytes[68..])?,
    })
}

#[derive(Default, Debug)]
struct dynamic_tags {
    strtab: Option<u64>,
    strsz: Option<u64>,
    flags: Option<u64>,
    soname: Option<u64>,
    needed: [u64; 2],
    count: usize,
}

impl dynamic_tags {
    fn parse(bytes: &[u8]) -> Result<Self, error> {
        if !bytes.len().is_multiple_of(16) || bytes.len() / 16 > 256 {
            return Err(error::dynamic);
        }
        let mut tags = Self::default();
        for entry in bytes.chunks_exact(16) {
            let tag = u64::from_le_bytes(entry[..8].try_into().unwrap());
            let value = u64::from_le_bytes(entry[8..].try_into().unwrap());
            let slot = match tag {
                0 => return Ok(tags),
                1 => {
                    *tags.needed.get_mut(tags.count).ok_or(error::dependency)? = value;
                    tags.count += 1;
                    continue;
                }
                5 => &mut tags.strtab,
                10 => &mut tags.strsz,
                14 => &mut tags.soname,
                0x6fff_fffb => &mut tags.flags,
                // RPATH, RUNPATH, DEPAUDIT, AUDIT, AUXILIARY and FILTER.
                15 | 29 | 0x6fff_fefb | 0x6fff_fefc | 0x7fff_fffd | 0x7fff_ffff => {
                    return Err(error::search_policy);
                }
                // Relocations, hashes, symbols, etc. remain unqualified.
                _ => continue,
            };
            if slot.replace(value).is_some() {
                return Err(error::dynamic);
            }
        }
        Err(error::dynamic)
    }

    fn strings<'a>(&self, plan: load_plan<'a>) -> Result<&'a [u8], error> {
        let size = self.strsz.ok_or(error::string_table)?;
        let start = file_offset(plan, self.strtab.ok_or(error::string_table)?, size)
            .ok_or(error::string_table)?;
        let bytes = &plan.source()[start as usize..(start + size) as usize];
        if bytes.first() != Some(&0) || bytes.last() != Some(&0) {
            return Err(error::string_table);
        }
        Ok(bytes)
    }
}

fn string_at(bytes: &[u8], offset: u64) -> Result<&str, error> {
    let start = usize::try_from(offset).map_err(|_| error::string_table)?;
    let tail = bytes.get(start..).ok_or(error::string_table)?;
    let len = tail
        .iter()
        .position(|b| *b == 0)
        .ok_or(error::string_table)?;
    core::str::from_utf8(&tail[..len]).map_err(|_| error::string_table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linux_image::{image, limits, pt_dynamic, pt_load};

    const base: u64 = 0x2000;
    const note: usize = 352;
    const dynamic: usize = 688;
    const strings: usize = 900;
    fn word(bytes: &mut [u8], pos: usize, value: u64) {
        bytes[pos..pos + 8].copy_from_slice(&value.to_le_bytes());
    }

    // Sectionless synthetic program. In particular, DT_STRTAB is a virtual
    // address, neither a file offset nor a guest address including the bias.
    fn sample() -> [u8; 1024] {
        let mut bytes = [0u8; 1024];
        bytes[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        bytes[16..24].copy_from_slice(&[3, 0, 62, 0, 1, 0, 0, 0]);
        word(&mut bytes, 24, base + 1000);
        word(&mut bytes, 32, 64);
        bytes[52..58].copy_from_slice(&[64, 0, 56, 0, 4, 0]);
        let headers = [
            (pt_interp, 4, 304, 21, 1),
            (pt_load, 5, 0, 1024, 4096),
            (pt_note, 4, note as u64, 152, 4),
            (pt_dynamic, 4, dynamic as u64, 96, 8),
        ];
        for (i, (kind, flags, off, len, align)) in headers.into_iter().enumerate() {
            let at = 64 + i * 56;
            word(&mut bytes, at, u64::from(kind) | flags << 32);
            word(&mut bytes, at + 8, off);
            word(&mut bytes, at + 16, base + off);
            word(&mut bytes, at + 32, len);
            word(&mut bytes, at + 40, len);
            word(&mut bytes, at + 48, align);
        }
        bytes[304..324].copy_from_slice(interpreter.as_bytes());
        word(&mut bytes, note, 8 | (132 << 32));
        bytes[note + 8] = 1;
        bytes[note + 12..note + 20].copy_from_slice(b"Android\0");
        bytes[note + 20] = 35;
        bytes[note + 24..note + 27].copy_from_slice(b"r30");
        bytes[note + 88..note + 91].copy_from_slice(b"123");
        let names = b"\0libc.so\0libdl.so\0";
        bytes[strings..strings + names.len()].copy_from_slice(names);
        for (i, (tag, value)) in [
            (5, base + strings as u64),
            (10, names.len() as u64),
            (1, 9),
            (1, 1),
            (0x6fff_fffb, df_1_pie),
        ]
        .into_iter()
        .enumerate()
        {
            word(&mut bytes, dynamic + 16 * i, tag);
            word(&mut bytes, dynamic + 16 * i + 8, value);
        }
        bytes
    }

    fn check(bytes: &[u8]) -> Result<facts<'_>, error> {
        let budget = limits {
            image_bytes: 1024,
            program_headers: 4,
            load_segments: 1,
            mapped_pages: 1,
        };
        let plan = image::parse(bytes, budget)
            .unwrap()
            .plan(0x4000_0000, image_role::executable)
            .unwrap();
        inspect(plan, role::program)
    }

    #[test]
    fn uses_loaded_metadata_and_preserves_dependency_order() {
        let source = sample();
        let facts = check(&source).unwrap();
        assert_eq!(
            facts.ident,
            Some(identity {
                ndk: "r30",
                build: "123"
            })
        );
        assert_eq!(facts.needed(), ["libdl.so", "libc.so"]);
        assert_eq!(facts.soname, None);
    }

    #[test]
    fn rejects_unsupported_or_ambiguous_ndk_notes() {
        let mut bytes = sample();
        bytes[note + 20] = 34;
        assert_eq!(check(&bytes).unwrap_err(), error::api_level(34));
        for at in [
            note,
            note + 4,
            note + 8,
            note + 12,
            note + 24,
            note + 87,
            note + 88,
        ] {
            let mut bytes = sample();
            bytes[at] = 255;
            assert_eq!(check(&bytes).unwrap_err(), error::note);
        }
        let mut bytes = sample();
        bytes.copy_within(note..note + 152, note + 152);
        word(&mut bytes, 64 + 2 * 56 + 32, 304);
        word(&mut bytes, 64 + 2 * 56 + 40, 304);
        assert_eq!(check(&bytes).unwrap_err(), error::note);
        assert_eq!(note_field(&[0; 3], 3), Err(error::note));
        assert_eq!(note_field(&[], u32::MAX), Err(error::note));
    }

    #[test]
    fn rejects_ambiguous_dynamic_data_and_unmapped_strings() {
        for (offset, value, reason) in [
            (8, strings as u64, error::string_table),
            (8, base + 1020, error::string_table),
            (24, u64::MAX, error::string_table),
            (40, 18, error::string_table),
            (40, 1, error::dependency),
            (64, 5, error::dynamic),
            (64, 29, error::search_policy),
            (72, 0, error::image_role),
            (80, 1, error::dependency),
            (80, 21, error::dynamic),
        ] {
            let mut source = sample();
            word(&mut source, dynamic + offset, value);
            assert_eq!(check(&source).unwrap_err(), reason);
        }
    }
}
