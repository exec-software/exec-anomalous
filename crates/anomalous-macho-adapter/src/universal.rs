//! Bounded reading of a universal archive: the container that holds one thin
//! image per architecture.
//!
//! A Darwin binary taken from install media is usually universal, so refusing
//! one without a way to pick a slice refuses the real inputs. This reads the
//! table of contents and hands back the bytes of one architecture. It copies
//! nothing and admits nothing: the slice it returns still has to satisfy
//! [`crate::inspect`] on its own.
//!
//! **The archive header is always big-endian**, whatever the slices inside it
//! are. That is the one place in this crate where byte order is not the host's,
//! and reading it the wrong way yields implausible offsets rather than an
//! obvious failure, so the readers below are explicit about it.
use crate::{fat_cigam, fat_cigam_64, fat_magic, fat_magic_64};

/// Stock universal binaries carry two or three architectures. This bounds a
/// table of contents, not a design limit of the format.
pub const slice_limit: usize = 8;

const header_bytes: usize = 8;
const arch_bytes: usize = 20;
const arch_64_bytes: usize = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum error {
    /// Not a universal archive. Callers distinguish this from a damaged one.
    not_universal,
    truncated,
    /// No architectures, or more than `slice_limit`.
    slice_count,
    /// A slice that overflows, or reaches past the archive.
    slice_geometry,
    /// Two slices claiming the same bytes, or a slice overlapping the table of
    /// contents that describes it.
    slice_overlap,
    /// An alignment that is not a power of two, or a slice that does not sit
    /// on the boundary it declares.
    slice_alignment,
    /// Two entries for one architecture, so selection would be ambiguous.
    duplicate_architecture(u32),
    /// The archive holds no slice for the requested architecture.
    architecture_absent(u32),
}

fn be_u32(bytes: &[u8], offset: usize) -> Result<u32, error> {
    let end = offset.checked_add(4).ok_or(error::truncated)?;
    let field = bytes.get(offset..end).ok_or(error::truncated)?;
    Ok(u32::from_be_bytes([field[0], field[1], field[2], field[3]]))
}

fn be_u64(bytes: &[u8], offset: usize) -> Result<u64, error> {
    let end = offset.checked_add(8).ok_or(error::truncated)?;
    let field = bytes.get(offset..end).ok_or(error::truncated)?;
    Ok(u64::from_be_bytes([
        field[0], field[1], field[2], field[3], field[4], field[5], field[6], field[7],
    ]))
}

/// Whether these bytes open a universal archive, in either spelling and either
/// offset width. Cheap enough to call before deciding how to read a file.
pub fn is_universal(bytes: &[u8]) -> bool {
    matches!(bytes.first_chunk::<4>(), Some(first) if {
        let value = u32::from_le_bytes(*first);
        value == fat_magic || value == fat_cigam || value == fat_magic_64 || value == fat_cigam_64
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct architecture {
    pub cpu_type: u32,
    pub cpu_subtype: u32,
    pub offset: u64,
    pub size: u64,
    /// The slice begins on a `1 << align` boundary.
    pub align: u32,
}

/// A validated table of contents. Holding one proves every slice lies inside
/// the file, that no two slices overlap each other or the table, and that each
/// architecture appears once.
#[derive(Clone, Copy, Debug)]
pub struct archive {
    slices: [architecture; slice_limit],
    count: usize,
    wide: bool,
}

impl archive {
    pub fn parse(bytes: &[u8]) -> Result<Self, error> {
        let magic = u32::from_le_bytes(*bytes.first_chunk::<4>().ok_or(error::truncated)?);
        let wide = match magic {
            m if m == fat_magic || m == fat_cigam => false,
            m if m == fat_magic_64 || m == fat_cigam_64 => true,
            _ => return Err(error::not_universal),
        };
        let count = be_u32(bytes, 4)? as usize;
        if count == 0 || count > slice_limit {
            return Err(error::slice_count);
        }
        let stride = if wide { arch_64_bytes } else { arch_bytes };
        let table_end = header_bytes
            .checked_add(count.checked_mul(stride).ok_or(error::slice_count)?)
            .ok_or(error::slice_count)?;
        if table_end > bytes.len() {
            return Err(error::truncated);
        }

        let mut slices = [architecture::default(); slice_limit];
        for (index, slice) in slices[..count].iter_mut().enumerate() {
            let at = header_bytes + index * stride;
            *slice = architecture {
                cpu_type: be_u32(bytes, at)?,
                cpu_subtype: be_u32(bytes, at + 4)?,
                offset: if wide {
                    be_u64(bytes, at + 8)?
                } else {
                    u64::from(be_u32(bytes, at + 8)?)
                },
                size: if wide {
                    be_u64(bytes, at + 16)?
                } else {
                    u64::from(be_u32(bytes, at + 12)?)
                },
                align: if wide {
                    be_u32(bytes, at + 24)?
                } else {
                    be_u32(bytes, at + 16)?
                },
            };
        }

        for (index, slice) in slices[..count].iter().enumerate() {
            let end = slice
                .offset
                .checked_add(slice.size)
                .ok_or(error::slice_geometry)?;
            if end > bytes.len() as u64 {
                return Err(error::slice_geometry);
            }
            // A slice may not sit on top of the table that describes it.
            if slice.offset < table_end as u64 && slice.size != 0 {
                return Err(error::slice_overlap);
            }
            if slice.align >= 64 || !slice.offset.is_multiple_of(1u64 << slice.align) {
                return Err(error::slice_alignment);
            }
            for other in &slices[..index] {
                if other.cpu_type == slice.cpu_type {
                    return Err(error::duplicate_architecture(slice.cpu_type));
                }
                let other_end = other.offset + other.size;
                if slice.offset < other_end && other.offset < end {
                    return Err(error::slice_overlap);
                }
            }
        }
        Ok(Self {
            slices,
            count,
            wide,
        })
    }

    pub fn architectures(&self) -> &[architecture] {
        &self.slices[..self.count]
    }

    /// True when the archive uses 64-bit slice offsets.
    pub fn wide(&self) -> bool {
        self.wide
    }

    /// Borrow the bytes of one architecture. The caller still has to admit
    /// them: a slice inside a well-formed archive can be any shape at all.
    pub fn select<'a>(&self, bytes: &'a [u8], cpu_type: u32) -> Result<&'a [u8], error> {
        let slice = self
            .architectures()
            .iter()
            .find(|entry| entry.cpu_type == cpu_type)
            .ok_or(error::architecture_absent(cpu_type))?;
        let start = slice.offset as usize;
        let end = start + slice.size as usize;
        bytes.get(start..end).ok_or(error::slice_geometry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cpu_type_arm64, cpu_type_x86_64};

    fn be(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_be_bytes());
    }

    fn be64(bytes: &mut [u8], at: usize, value: u64) {
        bytes[at..at + 8].copy_from_slice(&value.to_be_bytes());
    }

    /// Parsing must refuse this, and the reason is part of the test.
    fn refuses(bytes: &[u8]) -> error {
        archive::parse(bytes).unwrap_err()
    }

    /// Two narrow slices of sixteen bytes each, on sixteen-byte boundaries
    /// clear of the table of contents.
    fn narrow() -> [u8; 96] {
        let mut bytes = [0u8; 96];
        // The magic is stored big-endian, which on this host reads back as the
        // byte-swapped spelling.
        bytes[..4].copy_from_slice(&fat_magic.to_be_bytes());
        be(&mut bytes, 4, 2);
        for (index, (cpu, offset)) in [(cpu_type_x86_64, 64u32), (cpu_type_arm64, 80)]
            .into_iter()
            .enumerate()
        {
            let at = header_bytes + index * arch_bytes;
            be(&mut bytes, at, cpu);
            be(&mut bytes, at + 4, 3);
            be(&mut bytes, at + 8, offset);
            be(&mut bytes, at + 12, 16);
            be(&mut bytes, at + 16, 4);
        }
        bytes[64..80].fill(0xa5);
        bytes[80..96].fill(0x5a);
        bytes
    }

    fn wide() -> [u8; 112] {
        let mut bytes = [0u8; 112];
        bytes[..4].copy_from_slice(&fat_magic_64.to_be_bytes());
        be(&mut bytes, 4, 2);
        for (index, (cpu, offset)) in [(cpu_type_x86_64, 80u64), (cpu_type_arm64, 96)]
            .into_iter()
            .enumerate()
        {
            let at = header_bytes + index * arch_64_bytes;
            be(&mut bytes, at, cpu);
            be(&mut bytes, at + 4, 3);
            be64(&mut bytes, at + 8, offset);
            be64(&mut bytes, at + 16, 16);
            be(&mut bytes, at + 24, 4);
        }
        bytes[80..96].fill(0xa5);
        bytes[96..112].fill(0x5a);
        bytes
    }

    #[test]
    fn a_two_architecture_archive_reports_both_and_selects_one() {
        let bytes = narrow();
        assert!(is_universal(&bytes));
        let archive = archive::parse(&bytes).unwrap();
        assert!(!archive.wide());
        let listed: [u32; 2] = [
            archive.architectures()[0].cpu_type,
            archive.architectures()[1].cpu_type,
        ];
        assert_eq!(listed, [cpu_type_x86_64, cpu_type_arm64]);
        assert_eq!(
            archive.select(&bytes, cpu_type_x86_64).unwrap(),
            &[0xa5; 16]
        );
        assert_eq!(archive.select(&bytes, cpu_type_arm64).unwrap(), &[0x5a; 16]);
    }

    #[test]
    fn a_sixty_four_bit_archive_is_read_with_the_wider_entries() {
        let bytes = wide();
        let archive = archive::parse(&bytes).unwrap();
        assert!(archive.wide());
        assert_eq!(archive.architectures().len(), 2);
        assert_eq!(
            archive.select(&bytes, cpu_type_x86_64).unwrap(),
            &[0xa5; 16]
        );
    }

    #[test]
    fn the_table_of_contents_is_read_big_endian() {
        let mut bytes = narrow();
        // Two, written the wrong way round, is 33,554,432 architectures.
        bytes[4..8].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(refuses(&bytes), error::slice_count);
        // An offset read the wrong way round would land outside the file.
        let mut swapped = narrow();
        swapped[header_bytes + 8..header_bytes + 12].copy_from_slice(&64u32.to_le_bytes());
        assert_eq!(refuses(&swapped), error::slice_geometry);
    }

    #[test]
    fn a_thin_image_is_not_a_universal_archive() {
        let mut bytes = narrow();
        bytes[..4].copy_from_slice(&crate::mh_magic_64.to_le_bytes());
        assert!(!is_universal(&bytes));
        assert_eq!(refuses(&bytes), error::not_universal);
        assert_eq!(refuses(&[]), error::truncated);
    }

    #[test]
    fn an_empty_or_oversized_table_is_refused() {
        for count in [0u32, slice_limit as u32 + 1, u32::MAX] {
            let mut bytes = narrow();
            be(&mut bytes, 4, count);
            assert_eq!(refuses(&bytes), error::slice_count);
        }
    }

    #[test]
    fn a_table_longer_than_the_file_is_refused() {
        let mut bytes = narrow();
        be(&mut bytes, 4, 8);
        assert_eq!(refuses(&bytes), error::truncated);
    }

    #[test]
    fn a_slice_reaching_past_the_archive_is_refused() {
        let mut bytes = narrow();
        be(&mut bytes, header_bytes + 12, 64);
        assert_eq!(refuses(&bytes), error::slice_geometry);
    }

    #[test]
    fn a_slice_extent_may_not_overflow() {
        let mut bytes = wide();
        be64(&mut bytes, header_bytes + 8, u64::MAX - 15);
        be64(&mut bytes, header_bytes + 16, 64);
        assert_eq!(refuses(&bytes), error::slice_geometry);
    }

    #[test]
    fn overlapping_slices_are_refused() {
        let mut bytes = narrow();
        // Point arm64 at the same bytes as x86-64.
        be(&mut bytes, header_bytes + arch_bytes + 8, 64);
        assert_eq!(refuses(&bytes), error::slice_overlap);
    }

    #[test]
    fn a_slice_over_its_own_table_of_contents_is_refused() {
        let mut bytes = narrow();
        be(&mut bytes, header_bytes + 8, 0);
        assert_eq!(refuses(&bytes), error::slice_overlap);
        // A zero-length slice inside the table is vacuous, not an overlap.
        let mut empty = narrow();
        be(&mut empty, header_bytes + 8, 0);
        be(&mut empty, header_bytes + 12, 0);
        assert!(archive::parse(&empty).is_ok());
    }

    #[test]
    fn a_slice_off_its_declared_boundary_is_refused() {
        let mut bytes = narrow();
        be(&mut bytes, header_bytes + 16, 12);
        assert_eq!(refuses(&bytes), error::slice_alignment);
        // An alignment no shift can express is refused rather than wrapped.
        let mut absurd = narrow();
        be(&mut absurd, header_bytes + 16, 64);
        assert_eq!(refuses(&absurd), error::slice_alignment);
    }

    #[test]
    fn two_entries_for_one_architecture_are_refused() {
        let mut bytes = narrow();
        be(&mut bytes, header_bytes + arch_bytes, cpu_type_x86_64);
        assert_eq!(
            refuses(&bytes),
            error::duplicate_architecture(cpu_type_x86_64)
        );
    }

    #[test]
    fn an_absent_architecture_is_named_rather_than_guessed() {
        let bytes = narrow();
        let archive = archive::parse(&bytes).unwrap();
        assert_eq!(
            archive.select(&bytes, 0x0100_0012),
            Err(error::architecture_absent(0x0100_0012))
        );
    }

    #[test]
    fn a_selected_slice_is_still_only_bytes() {
        // A well-formed archive says nothing about what is inside a slice.
        let bytes = narrow();
        let archive = archive::parse(&bytes).unwrap();
        let slice = archive.select(&bytes, cpu_type_x86_64).unwrap();
        assert!(crate::inspect(slice).is_err());
    }
}
