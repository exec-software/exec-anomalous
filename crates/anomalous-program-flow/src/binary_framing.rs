//! Shared framing for bounded NIL executable containers.

use crate::error;

const magic: &[u8; 4] = b"NIL\0";
const type_annotations_flag: u32 = 2;
const section_header_bytes: usize = 20;
const maximum_sections: usize = 7;
const maximum_binary_string_bytes: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum version {
    v3,
    v5,
}

#[derive(Clone, Copy)]
pub enum section {
    types,
    functions,
    constants,
    symbols,
    module,
    classes,
    source_debug,
}

impl section {
    fn decode(tag: u32, version: version) -> Result<Self, error> {
        Ok(match tag {
            1 => Self::types,
            2 => Self::functions,
            3 => Self::constants,
            4 => Self::symbols,
            5 => Self::module,
            7 if version == version::v5 => Self::classes,
            8 if version == version::v5 => Self::source_debug,
            _ => return Err(error::layout),
        })
    }
}

/// Validates version, flags, multiplicity, and complete byte coverage before
/// issuing cursors scoped to individual sections. This checks the container.
/// The selected decoder must still validate every section payload.
pub struct framing<'a> {
    pub version: version,
    pub annotates_types: bool,
    sections: [Option<&'a [u8]>; maximum_sections],
}

impl<'a> framing<'a> {
    pub fn parse(edition: &'a [u8], size_limit: usize) -> Result<Self, error> {
        if edition.len() > size_limit {
            return Err(error::limit);
        }
        if !edition.starts_with(magic) {
            return Err(error::edition);
        }
        let mut header = cursor::new(edition);
        header.take(magic.len())?;
        let (version, section_count) = match header.u32()? {
            3 => (version::v3, 5),
            5 => (version::v5, 7),
            _ => return Err(error::version),
        };
        let flags = header.u32()?;
        if flags & !type_annotations_flag != 0 {
            return Err(error::encoding);
        }
        if header.u32()? != section_count {
            return Err(error::layout);
        }

        let table_end = header.position() + section_count as usize * section_header_bytes;
        let mut sections = [None; maximum_sections];
        let mut ranges = [(0, 0); maximum_sections];
        let ranges = &mut ranges[..section_count as usize];
        // The count matches the full permitted set for this version. Checking
        // membership and uniqueness therefore also proves completeness.
        for range in ranges.iter_mut() {
            let section = section::decode(header.u32()?, version)?;
            let offset = usize::try_from(header.u64()?).map_err(|_| error::layout)?;
            let size = usize::try_from(header.u64()?).map_err(|_| error::layout)?;
            let end = offset.checked_add(size).ok_or(error::layout)?;
            if sections[section as usize].is_some() || offset < table_end || size == 0 {
                return Err(error::layout);
            }
            sections[section as usize] = Some(edition.get(offset..end).ok_or(error::layout)?);
            *range = (offset, end);
        }
        ranges.sort_unstable();
        let mut covered = table_end;
        for &(start, end) in ranges.iter() {
            if covered != start {
                return Err(error::layout);
            }
            covered = end;
        }
        if covered != edition.len() {
            return Err(error::layout);
        }
        Ok(Self {
            version,
            annotates_types: flags & type_annotations_flag != 0,
            sections,
        })
    }

    pub fn section(&self, section: section) -> Result<cursor<'a>, error> {
        self.sections[section as usize]
            .map(cursor::new)
            .ok_or(error::layout)
    }
}

pub struct cursor<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> cursor<'a> {
    pub const fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    pub const fn position(&self) -> usize {
        self.position
    }

    pub fn consumed_since(&self, start: usize) -> Result<&'a [u8], error> {
        self.data.get(start..self.position).ok_or(error::layout)
    }

    pub fn take(&mut self, count: usize) -> Result<&'a [u8], error> {
        let end = self.position.checked_add(count).ok_or(error::layout)?;
        let value = self.data.get(self.position..end).ok_or(error::layout)?;
        self.position = end;
        Ok(value)
    }

    fn array<const n: usize>(&mut self) -> Result<[u8; n], error> {
        self.take(n)?.try_into().map_err(|_| error::layout)
    }

    pub fn u32(&mut self) -> Result<u32, error> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn u64(&mut self) -> Result<u64, error> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    pub fn string(&mut self) -> Result<&'a str, error> {
        let len = usize::try_from(self.u32()?).map_err(|_| error::limit)?;
        if len > maximum_binary_string_bytes {
            return Err(error::limit);
        }
        core::str::from_utf8(self.take(len)?).map_err(|_| error::encoding)
    }

    pub fn finish(self) -> Result<(), error> {
        if self.position != self.data.len() {
            return Err(error::layout);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::vec::Vec;

    fn edition(version: u32, flags: u32, tags: &[u32]) -> Vec<u8> {
        let payload = 16 + tags.len() * section_header_bytes;
        let mut bytes = Vec::from(*magic);
        bytes.extend(version.to_le_bytes());
        bytes.extend(flags.to_le_bytes());
        bytes.extend((tags.len() as u32).to_le_bytes());
        for (index, tag) in tags.iter().enumerate() {
            bytes.extend(tag.to_le_bytes());
            bytes.extend(((payload + index * 4) as u64).to_le_bytes());
            bytes.extend(4u64.to_le_bytes());
        }
        for tag in tags {
            bytes.extend(tag.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn reads_v3_and_v5_sections_by_identity() {
        let v3 = edition(3, 2, &[1, 2, 3, 4, 5]);
        let v3 = framing::parse(&v3, v3.len()).unwrap();
        assert_eq!(v3.version, version::v3);
        assert!(v3.annotates_types);
        assert_eq!(v3.section(section::source_debug).err(), Some(error::layout));
        let v5 = edition(5, 0, &[1, 7, 2, 3, 4, 5, 8]);
        let v5 = framing::parse(&v5, v5.len()).unwrap();
        assert_eq!(v5.version, version::v5);
        assert!(!v5.annotates_types);
        let mut classes = v5.section(section::classes).unwrap();
        assert_eq!(classes.u32().unwrap(), 7);
        assert_eq!(classes.finish(), Ok(()));
    }

    #[test]
    fn accepts_section_table_entries_independent_of_physical_order() {
        let mut bytes = edition(3, 0, &[1, 2, 3, 4, 5]);
        let first: [u8; section_header_bytes] = bytes[16..36].try_into().unwrap();
        bytes.copy_within(36..56, 16);
        bytes[36..56].copy_from_slice(&first);
        let sections = framing::parse(&bytes, bytes.len()).unwrap();
        assert_eq!(sections.section(section::types).unwrap().u32().unwrap(), 1);
        assert_eq!(
            sections.section(section::functions).unwrap().u32().unwrap(),
            2
        );
    }

    #[test]
    fn rejects_wrong_header_or_section_set() {
        for (bytes, expected) in [
            (Vec::from(*b"NILI"), error::edition),
            (edition(4, 0, &[1, 2, 3, 4, 5]), error::version),
            (edition(3, 1, &[1, 2, 3, 4, 5]), error::encoding),
            (edition(5, 4, &[1, 7, 2, 3, 4, 5, 8]), error::encoding),
            (edition(5, 0, &[1, 2, 3, 4, 5]), error::layout),
            (edition(3, 0, &[1, 2, 3, 4, 4]), error::layout),
            (edition(3, 0, &[1, 2, 3, 4, 8]), error::layout),
        ] {
            assert_eq!(framing::parse(&bytes, bytes.len()).err(), Some(expected));
        }
        let bytes = edition(3, 0, &[1, 2, 3, 4, 5]);
        assert_eq!(
            framing::parse(&bytes, bytes.len() - 1).err(),
            Some(error::limit)
        );
    }

    #[test]
    fn rejects_incomplete_or_overlapping_span_coverage() {
        let canonical = edition(3, 0, &[1, 2, 3, 4, 5]);
        let size_limit = canonical.len() + 1;
        for length in 4..canonical.len() {
            assert_eq!(
                framing::parse(&canonical[..length], size_limit).err(),
                Some(error::layout)
            );
        }
        for (field, value) in [
            (20, 115u64),
            (20, 117),
            (40, 119),
            (40, 121),
            (28, 0),
            (28, u64::MAX),
            (20, u64::MAX),
        ] {
            let mut bytes = canonical.clone();
            bytes[field..field + 8].copy_from_slice(&value.to_le_bytes());
            assert_eq!(
                framing::parse(&bytes, size_limit).err(),
                Some(error::layout)
            );
        }
        let mut padded = canonical;
        padded.push(0);
        assert_eq!(
            framing::parse(&padded, size_limit).err(),
            Some(error::layout)
        );
    }

    #[test]
    fn cursor_requires_utf8_and_exact_payload_consumption() {
        let mut bounded = cursor::new(b"\x02\0\0\0\xc3\xa9\x08");
        assert_eq!(bounded.string(), Ok("é"));
        assert_eq!(bounded.position(), 6);
        assert_eq!(bounded.u32(), Err(error::layout));
        assert_eq!(bounded.take(1), Ok(&[8][..]));
        assert_eq!(bounded.finish(), Ok(()));

        let mut invalid = cursor::new(b"\x01\0\0\0\xff");
        assert_eq!(invalid.string(), Err(error::encoding));
        let mut truncated = cursor::new(b"\x02\0\0\0e");
        assert_eq!(truncated.string(), Err(error::layout));
        assert_eq!(truncated.finish(), Err(error::layout));
        assert_eq!(cursor::new(b"\xff\xff\xff\xff").string(), Err(error::limit));
    }
}
