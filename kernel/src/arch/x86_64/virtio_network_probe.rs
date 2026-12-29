//! Running the virtio network preparation against real hardware.
//!
//! Everything the preparation decides is settled in modules that take their
//! register access as an argument, so this supplies the one implementation
//! that touches a device and reports what came back. It is the only place in
//! this sequence that performs port I/O.
//!
//! The report is flat and owns no pointer, so the caller can write it out
//! without reaching back into anything described here.

use super::device_region::configuration_access;
use super::virtio_network::{prepare, prepare_error};
use super::virtio_pci::structure_kind;

/// What the probe saw, in a shape that can be written to a log as it stands.
pub struct virtio_network_report {
    /// Whether a function was prepared. When false, `refusal` says why and
    /// every address below is zero.
    pub found: bool,
    /// A stable short reason, empty when a function was prepared.
    pub refusal: &'static str,
    /// Which structure the refusal concerns, empty when it concerns none.
    pub refused_structure: &'static str,
    pub address: u32,
    pub common_base: u64,
    pub common_length: u32,
    pub notify_base: u64,
    pub notify_length: u32,
    pub notify_multiplier: u32,
}

const fn named(kind: structure_kind) -> &'static str {
    match kind {
        structure_kind::common => "common",
        structure_kind::notify => "notify",
        structure_kind::interrupt_status => "interrupt_status",
        structure_kind::device => "device",
        structure_kind::configuration_access => "configuration_access",
        structure_kind::shared_memory => "shared_memory",
    }
}

/// A refusal becomes a fixed pair of words, so a log line never carries a
/// message that moves when the code is rearranged.
const fn refused(error: prepare_error) -> (&'static str, &'static str) {
    match error {
        prepare_error::absent => ("absent", ""),
        prepare_error::ambiguous => ("ambiguous", ""),
        prepare_error::unstable => ("unstable", ""),
        prepare_error::structure_absent(kind) => ("structure_absent", named(kind)),
        prepare_error::structure_ambiguous(kind) => ("structure_ambiguous", named(kind)),
        prepare_error::region_absent(kind) => ("region_absent", named(kind)),
        prepare_error::region_not_memory(kind) => ("region_not_memory", named(kind)),
        prepare_error::outside_region(kind) => ("outside_region", named(kind)),
    }
}

fn reported(
    result: Result<super::virtio_network::prepared, prepare_error>,
) -> virtio_network_report {
    match result {
        Ok(ready) => virtio_network_report {
            found: true,
            refusal: "",
            refused_structure: "",
            address: ready.address,
            common_base: ready.common.base,
            common_length: ready.common.length,
            notify_base: ready.notify.base,
            notify_length: ready.notify.length,
            notify_multiplier: ready.notify_multiplier,
        },
        Err(error) => {
            let (refusal, refused_structure) = refused(error);
            virtio_network_report {
                found: false,
                refusal,
                refused_structure,
                address: 0,
                common_base: 0,
                common_length: 0,
                notify_base: 0,
                notify_length: 0,
                notify_multiplier: 0,
            }
        }
    }
}

#[cfg(not(test))]
struct ports;

#[cfg(not(test))]
impl configuration_access for ports {
    fn read(&mut self, address: u32) -> u32 {
        use core::arch::asm;
        // SAFETY: the caller runs on the single bootstrap processor with
        // interrupts masked and no competing user of the selector, as
        // ADR 0288 requires. Only the address latch is written here and the
        // data port is read.
        unsafe {
            let value: u32;
            asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") address, options(nostack, preserves_flags));
            asm!("in eax, dx", in("dx") 0xcfcu16, out("eax") value, options(nostack, preserves_flags));
            value
        }
    }

    fn write(&mut self, address: u32, value: u32) {
        use core::arch::asm;
        // SAFETY: as above. The measurement writes only registers it has just
        // read and restores each one, and it never enables decoding or bus
        // mastering; see ADR 0288.
        unsafe {
            asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") address, options(nostack, preserves_flags));
            asm!("out dx, eax", in("dx") 0xcfcu16, in("eax") value, options(nostack, preserves_flags));
        }
    }
}

/// Probe for one virtio network function and report what was found.
///
/// Must run on the bootstrap processor with interrupts masked. The selector
/// latch is saved and restored around the whole probe, because other code
/// reads it without expecting another user, and the measurement leaves it
/// pointing somewhere of its own choosing.
#[cfg(not(test))]
pub fn probe() -> virtio_network_report {
    use core::arch::asm;
    // SAFETY: single bootstrap processor, interrupts masked. The latch is read
    // first and put back last so the probe leaves no trace in it, matching
    // what display_pci already does.
    unsafe {
        let before: u32;
        asm!("in eax, dx", in("dx") 0xcf8u16, out("eax") before, options(nostack, preserves_flags));
        let report = reported(prepare(&mut ports));
        asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") before, options(nostack, preserves_flags));
        report
    }
}

#[cfg(test)]
mod tests {
    use super::super::virtio_network::{placement, prepared};
    use super::*;

    #[test]
    fn a_prepared_function_is_reported_whole() {
        let report = reported(Ok(prepared {
            address: 0x8000_2000,
            common: placement {
                base: 0x1_0000_0000,
                length: 0x1000,
            },
            notify: placement {
                base: 0x1_0000_3000,
                length: 0x1000,
            },
            notify_multiplier: 4,
        }));
        assert!(report.found);
        assert_eq!(report.refusal, "");
        assert_eq!(report.refused_structure, "");
        assert_eq!(report.address, 0x8000_2000);
        assert_eq!(report.common_base, 0x1_0000_0000);
        assert_eq!(report.notify_base, 0x1_0000_3000);
        assert_eq!(report.notify_multiplier, 4);
    }

    #[test]
    fn every_refusal_has_a_reason_and_leaves_no_address_behind() {
        for error in [
            prepare_error::absent,
            prepare_error::ambiguous,
            prepare_error::unstable,
            prepare_error::structure_absent(structure_kind::notify),
            prepare_error::structure_ambiguous(structure_kind::common),
            prepare_error::region_absent(structure_kind::common),
            prepare_error::region_not_memory(structure_kind::common),
            prepare_error::outside_region(structure_kind::notify),
        ] {
            let report = reported(Err(error));
            assert!(!report.found, "{error:?} reported as found");
            assert!(!report.refusal.is_empty(), "{error:?} has no reason");
            // A refusal that still carried an address would invite a caller to
            // use one that was never checked.
            assert_eq!(report.address, 0, "{error:?} kept an address");
            assert_eq!(report.common_base, 0, "{error:?} kept a common base");
            assert_eq!(report.notify_base, 0, "{error:?} kept a notify base");
            assert_eq!(report.notify_multiplier, 0, "{error:?} kept a multiplier");
        }
    }

    #[test]
    fn a_refusal_naming_a_structure_says_which_one() {
        assert_eq!(
            refused(prepare_error::outside_region(structure_kind::notify)),
            ("outside_region", "notify")
        );
        assert_eq!(
            refused(prepare_error::region_not_memory(structure_kind::common)),
            ("region_not_memory", "common")
        );
        // A refusal about the device as a whole names no structure.
        assert_eq!(refused(prepare_error::absent), ("absent", ""));
        assert_eq!(refused(prepare_error::unstable), ("unstable", ""));
    }

    #[test]
    fn the_reasons_are_distinct_so_a_log_line_identifies_one_cause() {
        let all = [
            refused(prepare_error::absent),
            refused(prepare_error::ambiguous),
            refused(prepare_error::unstable),
            refused(prepare_error::structure_absent(structure_kind::common)),
            refused(prepare_error::structure_ambiguous(structure_kind::common)),
            refused(prepare_error::region_absent(structure_kind::common)),
            refused(prepare_error::region_not_memory(structure_kind::common)),
            refused(prepare_error::outside_region(structure_kind::common)),
        ];
        for (index, left) in all.iter().enumerate() {
            for right in all.iter().skip(index + 1) {
                assert_ne!(left, right, "two refusals share a reason");
            }
        }
    }

    #[test]
    fn every_structure_kind_has_a_name() {
        for kind in [
            structure_kind::common,
            structure_kind::notify,
            structure_kind::interrupt_status,
            structure_kind::device,
            structure_kind::configuration_access,
            structure_kind::shared_memory,
        ] {
            assert!(!named(kind).is_empty(), "{kind:?} has no name");
        }
    }
}
