//! Read-only AHCI controller discovery for the q35 diagnostic image (ADR 0397).
//! No ownership request, engine operation, reset, interrupt change or data FIS.
//! A link says nothing about the attached medium or its readiness for commands.

use super::pci;

const controller: u32 = pci::selector | (31 << 11) | (2 << 8);
const ahci_class: u32 = 0x01_06_01;
const cap: u32 = 0;
const ghc: u32 = 0x04;
const pi: u32 = 0x0c;
const vs: u32 = 0x10;
const cap2: u32 = 0x24;
const bohc: u32 = 0x28;
const enabled: u32 = 1 << 31;
const reset: u32 = 1;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum refusal {
    controller_profile,
    invalid_abar,
    decode_disabled,
    #[cfg(not(test))]
    mapping_failed,
    register_bounds,
    unavailable,
    inactive,
    firmware_owned,
    invalid_ports,
    unstable,
    #[cfg(not(test))]
    unmap_failed,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct snapshot {
    pub version: u32,
    pub implemented: u32,
    pub linked: u32,
    pub empty: u32,
}

fn check_controller(function: &pci::pci_function, command: u32, bar: u32) -> Result<(), refusal> {
    if function.address != controller
        || (function.vendor, function.device) != (0x8086, 0x2922)
        || function.class >> 8 != ahci_class
        || function.header & 0x7f != 0
        || function.sizing != pci::pci_sizing::measured
    {
        return Err(refusal::controller_profile);
    }
    if command == u32::MAX || command & 2 == 0 {
        return Err(refusal::decode_disabled);
    }

    // Only the one-page ICH9 register file in the high PCI aperture of the
    // 256 MiB q35 proof. Re-read the restored BAR including its type bits.
    let region = function.regions[5];
    if region.wide
        || region.prefetchable
        || region.length != 4096
        || region.base & 4095 != 0
        || !(0xfeb0_0000..0xfec0_0000).contains(&region.base)
        || region.base != u64::from(bar)
    {
        return Err(refusal::invalid_abar);
    }
    Ok(())
}

fn port_status(port: u32) -> u32 {
    0x100 + port * 0x80 + 0x28
}

fn observe(length: u64, mut load: impl FnMut(u32) -> u32) -> Result<snapshot, refusal> {
    let mut read = |offset: u32| {
        if offset & 3 != 0 || u64::from(offset) + 4 > length {
            return Err(refusal::register_bounds);
        }
        match load(offset) {
            // All 32 ports may be exposed. Every other register read here
            // has reserved bits which cannot form an all-ones value.
            u32::MAX if offset != pi => Err(refusal::unavailable),
            value => Ok(value),
        }
    };
    let control = read(ghc)?;
    if control & (enabled | reset) != enabled {
        return Err(refusal::inactive);
    }
    let version = read(vs)?;
    if version >> 16 != 1 {
        return Err(refusal::unavailable);
    }
    // BOHC is optional from AHCI 1.2 onward. Never initiate a handoff.
    if version >= 0x0001_0200 && read(cap2)? & 1 != 0 && read(bohc)? & 0x13 != 2 {
        return Err(refusal::firmware_owned);
    }
    let count = (read(cap)? & 31) + 1;
    let implemented = read(pi)?;
    if implemented == 0 || implemented.count_ones() > count {
        return Err(refusal::invalid_ports);
    }
    // CAP.NP is a count, not an index limit. Preflight the highest implemented
    // port before reading any PxSSTS and never touch a hole in a sparse PI.
    if u64::from(port_status(31 - implemented.leading_zeros())) + 4 > length {
        return Err(refusal::register_bounds);
    }
    let mut ports = implemented;
    let mut linked = 0;
    let mut empty = 0;
    while ports != 0 {
        let port = ports.trailing_zeros();
        ports &= ports - 1;
        match read(port_status(port))? & 0xf {
            0 => empty |= 1 << port,
            3 => linked |= 1 << port,
            // Present without communication, offline or reserved. None of
            // these states is evidence of either an empty or a working link.
            _ => {}
        }
    }
    if read(pi)? != implemented || read(ghc)? != control {
        return Err(refusal::unstable);
    }
    Ok(snapshot {
        version,
        implemented,
        linked,
        empty,
    })
}

#[cfg(not(test))]
pub(super) fn probe(function: &pci::pci_function) -> Option<Result<snapshot, refusal>> {
    use super::device_mapping::{probe_error, probe_page};

    if function.class >> 8 != ahci_class {
        return None;
    }
    let command = pci::read_config(function.address, 4);
    let bar = pci::read_config(function.address, 0x24);
    if let Err(reason) = check_controller(function, command, bar) {
        return Some(Err(reason));
    }
    let region = function.regions[5];
    // SAFETY: The controller check admits only q35's restored ICH9 page.
    // PCI enumeration owns the selector with interrupts masked. The parser
    // reads only read-safe dwords, after checking each offset against ABAR.
    let result = unsafe {
        probe_page(region.base, |read| {
            observe(region.length, |offset| read(offset).unwrap_or(u32::MAX))
        })
    };
    Some(match result {
        Ok(observed) => observed,
        Err(probe_error::mapping_failed) => Err(refusal::mapping_failed),
        Err(probe_error::unmap_failed) => Err(refusal::unmap_failed),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regs(offset: u32) -> u32 {
        match offset {
            ghc => enabled,
            vs => 0x0001_0300,
            cap2 => 0,
            cap => 2,
            pi => 0b10_0101,
            0x128 => 0x133,
            0x228 => 0,
            0x3a8 => 1,
            _ => panic!("unexpected register read at {offset:x}"),
        }
    }

    #[test]
    fn sparse_ports_separate_empty_and_unestablished_links() {
        assert_eq!(
            observe(4096, regs),
            Ok(snapshot {
                version: 0x0001_0300,
                implemented: 37,
                linked: 1,
                empty: 4
            })
        );
    }

    #[test]
    fn refuses_bad_geometry_before_touching_a_port() {
        for (mask, length, reason) in [
            (0, 4096, refusal::invalid_ports),
            (15, 4096, refusal::invalid_ports),
            (0b10_0101, 0x3ab, refusal::register_bounds),
            (1 << 31, 4096, refusal::register_bounds),
        ] {
            assert_eq!(
                observe(length, |offset| {
                    assert!(offset < 0x100);
                    if offset == pi { mask } else { regs(offset) }
                }),
                Err(reason)
            );
        }
    }

    #[test]
    fn highest_port_and_all_ports_are_representable() {
        let result = observe(0x1100, |offset| match offset {
            cap => 31,
            pi => u32::MAX,
            0x10a8 => 3,
            0x100.. => 4,
            _ => regs(offset),
        })
        .unwrap();
        assert_eq!(result.linked, 1 << 31);
        assert_eq!(result.empty, 0);
    }

    #[test]
    fn inactive_and_unavailable_controllers_are_not_probed_further() {
        for value in [0, enabled | reset, u32::MAX] {
            assert!(
                observe(4096, |offset| {
                    assert_eq!(offset, ghc);
                    value
                })
                .is_err()
            );
        }
        for owner in [0, 1, 3, 18] {
            assert_eq!(
                observe(4096, |offset| match offset {
                    cap2 => 1,
                    bohc => owner,
                    cap | pi => panic!("controller is not ours"),
                    _ => regs(offset),
                }),
                Err(refusal::firmware_owned)
            );
        }
    }

    #[test]
    fn controller_disappearance_or_change_discards_the_snapshot() {
        let mut first = true;
        assert_eq!(
            observe(4096, |offset| {
                if offset == pi && !core::mem::take(&mut first) {
                    1
                } else {
                    regs(offset)
                }
            }),
            Err(refusal::unstable)
        );
        assert_eq!(
            observe(4096, |offset| if offset == 0x228 {
                u32::MAX
            } else {
                regs(offset)
            }),
            Err(refusal::unavailable)
        );
    }

    #[test]
    fn requires_the_restored_memory_bar_on_a_measured_ich9() {
        let base = 0xfebd_6000;
        let mut function = pci::pci_function {
            address: controller,
            vendor: 0x8086,
            device: 0x2922,
            class: ahci_class << 8,
            header: 0x80,
            multifunction: true,
            regions: [pci::pci_region::default(); pci::max_regions],
            sizing: pci::pci_sizing::measured,
            capabilities: [pci::pci_capability::default(); pci::max_capabilities],
            capability_count: 0,
            chain: pci::pci_chain::absent,
        };
        function.regions[5] = pci::pci_region {
            base: u64::from(base),
            length: 4096,
            ..Default::default()
        };
        assert_eq!(check_controller(&function, 2, base), Ok(()));
        assert_eq!(
            check_controller(&function, 0, base),
            Err(refusal::decode_disabled)
        );
        assert_eq!(
            check_controller(&function, 2, base + 4096),
            Err(refusal::invalid_abar)
        );
        for candidate in [0, 0x1000, 0xfebd_6004, 0xfec0_0000] {
            function.regions[5].base = u64::from(candidate);
            assert_eq!(
                check_controller(&function, 2, candidate),
                Err(refusal::invalid_abar)
            );
        }
        function.regions[5].base = u64::from(base);
        function.class = 0x01_06_00_01;
        assert_eq!(
            check_controller(&function, 2, base),
            Err(refusal::controller_profile)
        );
    }
}
