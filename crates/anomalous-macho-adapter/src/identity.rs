//! The identity a reviewer needs from a real Darwin image: which dynamic
//! linker it asks for, which libraries it names, which platform and SDK it was
//! built against, and its build UUID.
//!
//! Kept apart from the geometry in the same way the ELF adapter keeps the
//! Android profile apart from the shared layout. A loader needs the geometry;
//! a reviewer needs this. Neither authenticates an image: a name is a claim
//! the image makes about itself, never a credential, and nothing here is
//! resolved, searched for, or opened.
use crate::{
    error, image, lc_build_version, lc_id_dylib, lc_load_dylib, lc_load_dylinker, lc_uuid,
    lc_version_min_macosx,
};

/// A stock command names a handful of libraries. This bounds review evidence,
/// not the format.
pub const dylib_limit: usize = 16;

/// Platform numbering, confirmed against an independent reader rather than
/// taken from memory: each value below was encoded into a build-version
/// command and `llvm-readobj` was asked what it decoded.
pub const platform_macos: u32 = 1;
pub const platform_ios: u32 = 2;
pub const platform_tvos: u32 = 3;
pub const platform_watchos: u32 = 4;
pub const platform_bridgeos: u32 = 5;
pub const platform_mac_catalyst: u32 = 6;
pub const platform_ios_simulator: u32 = 7;
pub const platform_tvos_simulator: u32 = 8;
pub const platform_watchos_simulator: u32 = 9;
pub const platform_driverkit: u32 = 10;

/// The platform's short name, for review output. An unknown number is
/// reported as unknown rather than guessed at, because the list grows.
pub fn platform_name(platform: u32) -> Option<&'static str> {
    Some(match platform {
        1 => "macos",
        2 => "ios",
        3 => "tvos",
        4 => "watchos",
        5 => "bridgeos",
        6 => "macCatalyst",
        7 => "iossimulator",
        8 => "tvossimulator",
        9 => "watchossimulator",
        10 => "driverkit",
        _ => return None,
    })
}

/// An `X.Y.Z` version packed into one word, one byte each for the lower two
/// components. Darwin writes both minimum OS and SDK this way.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct version(u32);

impl version {
    pub fn major(self) -> u32 {
        self.0 >> 16
    }

    pub fn minor(self) -> u32 {
        (self.0 >> 8) & 0xff
    }

    pub fn patch(self) -> u32 {
        self.0 & 0xff
    }

    pub fn packed(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct build {
    pub platform: u32,
    pub min_os: version,
    pub sdk: version,
    /// True when the figures came from the older `LC_VERSION_MIN_MACOSX`,
    /// which names no platform. An Intel-era binary may carry only that.
    pub legacy: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct facts<'a> {
    dylinker: Option<&'a [u8]>,
    install_name: Option<&'a [u8]>,
    dylibs: [&'a [u8]; dylib_limit],
    count: usize,
    build: Option<build>,
    uuid: Option<[u8; 16]>,
}

impl<'a> facts<'a> {
    /// The dynamic linker the image asks for, verbatim. Conventionally
    /// `/usr/lib/dyld`, but the image's claim is reported rather than checked
    /// against that, because the path is evidence and not a guarantee.
    pub fn dylinker(&self) -> Option<&'a [u8]> {
        self.dylinker
    }

    /// A shared library's own install name, from `LC_ID_DYLIB`.
    pub fn install_name(&self) -> Option<&'a [u8]> {
        self.install_name
    }

    /// The libraries named, in the order the image names them. Order is
    /// preserved for review; it is not a load order and nothing is resolved.
    pub fn dylibs(&self) -> &[&'a [u8]] {
        &self.dylibs[..self.count]
    }

    pub fn build(&self) -> Option<build> {
        self.build
    }

    pub fn uuid(&self) -> Option<[u8; 16]> {
        self.uuid
    }
}

/// Read the identity commands of one already-parsed image. Walking the
/// commands again is deliberate: geometry and identity answer different
/// questions and are reported separately.
pub fn inspect<'a>(image: &image<'a>) -> Result<facts<'a>, error> {
    let mut facts = facts {
        dylinker: None,
        install_name: None,
        dylibs: [b""; dylib_limit],
        count: 0,
        build: None,
        uuid: None,
    };
    for next in image.commands() {
        let command = next?;
        match command.kind {
            k if k == lc_load_dylinker => {
                if command.bytes.len() < 12 {
                    return Err(error::command_size);
                }
                if facts.dylinker.is_some() {
                    return Err(error::duplicate_identity);
                }
                facts.dylinker = Some(command.string(8)?);
            }
            k if k == lc_id_dylib => {
                if command.bytes.len() < 24 {
                    return Err(error::command_size);
                }
                if facts.install_name.is_some() {
                    return Err(error::duplicate_identity);
                }
                facts.install_name = Some(command.string(8)?);
            }
            k if k == lc_load_dylib => {
                if command.bytes.len() < 24 {
                    return Err(error::command_size);
                }
                if facts.count == dylib_limit {
                    return Err(error::dylib_count);
                }
                facts.dylibs[facts.count] = command.string(8)?;
                facts.count += 1;
            }
            k if k == lc_uuid => {
                if command.bytes.len() < 24 {
                    return Err(error::command_size);
                }
                if facts.uuid.is_some() {
                    return Err(error::duplicate_identity);
                }
                let mut uuid = [0u8; 16];
                uuid.copy_from_slice(&command.bytes[8..24]);
                facts.uuid = Some(uuid);
            }
            k if k == lc_build_version => {
                if command.bytes.len() < 24 {
                    return Err(error::command_size);
                }
                // The modern command supersedes the legacy one where both are
                // present, and two modern ones are contradictory.
                if facts.build.is_some_and(|b| !b.legacy) {
                    return Err(error::duplicate_identity);
                }
                facts.build = Some(build {
                    platform: crate::u32_at(command.bytes, 8)?,
                    min_os: version(crate::u32_at(command.bytes, 12)?),
                    sdk: version(crate::u32_at(command.bytes, 16)?),
                    legacy: false,
                });
            }
            k if k == lc_version_min_macosx => {
                if command.bytes.len() < 16 {
                    return Err(error::command_size);
                }
                if facts.build.is_some() {
                    if facts.build.is_some_and(|b| b.legacy) {
                        return Err(error::duplicate_identity);
                    }
                    continue;
                }
                facts.build = Some(build {
                    platform: platform_macos,
                    min_os: version(crate::u32_at(command.bytes, 8)?),
                    sdk: version(crate::u32_at(command.bytes, 12)?),
                    legacy: true,
                });
            }
            _ => {}
        }
    }
    Ok(facts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cpu_type_x86_64, mh_execute, mh_magic_64};

    fn half(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn header(bytes: &mut [u8], count: u32, command_bytes: u32) {
        half(bytes, 0, mh_magic_64);
        half(bytes, 4, cpu_type_x86_64);
        half(bytes, 8, 3);
        half(bytes, 12, mh_execute);
        half(bytes, 16, count);
        half(bytes, 20, command_bytes);
    }

    /// A command whose `lc_str` offset is 8 or 24 and whose name follows it.
    fn named(bytes: &mut [u8], at: usize, kind: u32, size: u32, offset: u32, name: &[u8]) {
        half(bytes, at, kind);
        half(bytes, at + 4, size);
        half(bytes, at + 8, offset);
        let start = at + offset as usize;
        bytes[start..start + name.len()].copy_from_slice(name);
    }

    /// Linker, two libraries, a UUID and a modern build version.
    fn dynamic() -> [u8; 256] {
        let mut bytes = [0u8; 256];
        header(&mut bytes, 5, 184);
        named(&mut bytes, 32, lc_load_dylinker, 32, 12, b"/usr/lib/dyld");
        named(
            &mut bytes,
            64,
            lc_load_dylib,
            56,
            24,
            b"/usr/lib/libSystem.B.dylib",
        );
        named(
            &mut bytes,
            120,
            lc_load_dylib,
            48,
            24,
            b"/usr/lib/libc++.1.dylib",
        );
        half(&mut bytes, 168, lc_uuid);
        half(&mut bytes, 172, 24);
        for (index, byte) in bytes[176..192].iter_mut().enumerate() {
            *byte = index as u8;
        }
        half(&mut bytes, 192, lc_build_version);
        half(&mut bytes, 196, 24);
        half(&mut bytes, 200, platform_macos);
        half(&mut bytes, 204, 0x000d_0000);
        half(&mut bytes, 208, 0x000e_0100);
        half(&mut bytes, 212, 0);
        bytes
    }

    fn read(bytes: &[u8]) -> Result<facts<'_>, error> {
        inspect(&image::parse(bytes)?)
    }

    fn refuses(bytes: &[u8]) -> error {
        read(bytes).unwrap_err()
    }

    #[test]
    fn a_dynamic_program_reports_its_linker_libraries_platform_and_uuid() {
        let bytes = dynamic();
        let facts = read(&bytes).unwrap();
        assert_eq!(facts.dylinker(), Some(&b"/usr/lib/dyld"[..]));
        assert_eq!(facts.install_name(), None);
        let build = facts.build().unwrap();
        assert_eq!(build.platform, platform_macos);
        assert!(!build.legacy);
        assert_eq!(
            (
                build.min_os.major(),
                build.min_os.minor(),
                build.min_os.patch()
            ),
            (13, 0, 0)
        );
        assert_eq!(
            (build.sdk.major(), build.sdk.minor(), build.sdk.patch()),
            (14, 1, 0)
        );
        assert_eq!(facts.uuid().unwrap()[..4], [0, 1, 2, 3]);
    }

    #[test]
    fn library_order_is_preserved_for_review() {
        let bytes = dynamic();
        let facts = read(&bytes).unwrap();
        assert_eq!(
            facts.dylibs(),
            [
                &b"/usr/lib/libSystem.B.dylib"[..],
                &b"/usr/lib/libc++.1.dylib"[..]
            ]
        );
    }

    #[test]
    fn a_name_without_a_terminator_inside_its_command_is_refused() {
        let mut bytes = dynamic();
        // Fill the linker command's name field to its very end.
        for byte in &mut bytes[44..64] {
            *byte = b'A';
        }
        assert_eq!(refuses(&bytes), error::string_bounds);
    }

    #[test]
    fn a_name_offset_outside_its_command_is_refused() {
        let mut bytes = dynamic();
        half(&mut bytes, 40, 4096);
        assert_eq!(refuses(&bytes), error::string_bounds);
    }

    #[test]
    fn two_commands_claiming_one_piece_of_identity_are_refused() {
        for at in [32usize, 168, 192] {
            let mut bytes = dynamic();
            let kind = u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
            // Turn the second library into a duplicate of the command at `at`.
            let size = u32::from_le_bytes([bytes[124], bytes[125], bytes[126], bytes[127]]);
            half(&mut bytes, 120, kind);
            half(&mut bytes, 124, size);
            if kind == lc_load_dylinker {
                named(&mut bytes, 120, kind, size, 12, b"/usr/lib/dyld");
            }
            assert_eq!(refuses(&bytes), error::duplicate_identity);
        }
    }

    #[test]
    fn the_legacy_version_command_is_marked_and_the_modern_one_supersedes_it() {
        // Legacy alone: marked, and attributed to macOS, which it implies.
        let mut legacy = dynamic();
        half(&mut legacy, 192, lc_version_min_macosx);
        half(&mut legacy, 196, 16);
        half(&mut legacy, 200, 0x000a_0f06);
        half(&mut legacy, 204, 0x000a_0f06);
        half(&mut legacy, 208, 0);
        half(&mut legacy, 212, 0);
        // The last command shrank from 24 bytes to 16, so the region does too.
        half(&mut legacy, 20, 32 + 56 + 48 + 24 + 16);
        half(&mut legacy, 16, 5);
        let build = read(&legacy).unwrap().build().unwrap();
        assert!(build.legacy && build.platform == platform_macos);
        assert_eq!((build.min_os.major(), build.min_os.minor()), (10, 15));

        // Both present: the modern command wins and is not marked legacy.
        let mut both = dynamic();
        named(&mut both, 120, lc_version_min_macosx, 48, 8, &[]);
        half(&mut both, 128, 0x000a_0f06);
        half(&mut both, 132, 0x000a_0f06);
        let build = read(&both).unwrap().build().unwrap();
        assert!(!build.legacy);
        assert_eq!(build.min_os.major(), 13);
    }

    #[test]
    fn more_libraries_than_review_admits_is_refused() {
        let count = dylib_limit + 1;
        let mut bytes = [0u8; 32 + 32 * (dylib_limit + 1)];
        header(&mut bytes, count as u32, (32 * count) as u32);
        for index in 0..count {
            named(&mut bytes, 32 + index * 32, lc_load_dylib, 32, 24, b"a");
        }
        assert_eq!(refuses(&bytes), error::dylib_count);

        // Exactly the limit is admitted.
        let mut full = [0u8; 32 + 32 * dylib_limit];
        header(&mut full, dylib_limit as u32, (32 * dylib_limit) as u32);
        for index in 0..dylib_limit {
            named(&mut full, 32 + index * 32, lc_load_dylib, 32, 24, b"a");
        }
        assert_eq!(read(&full).unwrap().dylibs().len(), dylib_limit);
    }

    #[test]
    fn an_image_naming_nothing_reports_nothing_rather_than_failing() {
        let mut bytes = [0u8; 64];
        header(&mut bytes, 1, 24);
        half(&mut bytes, 32, lc_uuid);
        half(&mut bytes, 36, 24);
        let facts = read(&bytes).unwrap();
        assert!(facts.dylinker().is_none() && facts.build().is_none());
        assert!(facts.dylibs().is_empty());
        assert_eq!(facts.uuid(), Some([0u8; 16]));
    }

    /// These names are what `llvm-readobj --macho-version-min` prints for each
    /// value, checked by encoding all ten and reading its output back. They
    /// are not spelled from memory.
    #[test]
    fn every_platform_number_carries_the_name_an_independent_reader_prints() {
        for (number, name) in [
            (platform_macos, "macos"),
            (platform_ios, "ios"),
            (platform_tvos, "tvos"),
            (platform_watchos, "watchos"),
            (platform_bridgeos, "bridgeos"),
            (platform_mac_catalyst, "macCatalyst"),
            (platform_ios_simulator, "iossimulator"),
            (platform_tvos_simulator, "tvossimulator"),
            (platform_watchos_simulator, "watchossimulator"),
            (platform_driverkit, "driverkit"),
        ] {
            assert_eq!(platform_name(number), Some(name));
        }
        // The list grows, so an unseen number is unknown and not guessed.
        assert_eq!(platform_name(0), None);
        assert_eq!(platform_name(11), None);
    }

    #[test]
    fn a_version_word_splits_into_major_minor_and_patch() {
        let value = version(0x000c_0503);
        assert_eq!((value.major(), value.minor(), value.patch()), (12, 5, 3));
        assert_eq!(value.packed(), 0x000c_0503);
    }
}
