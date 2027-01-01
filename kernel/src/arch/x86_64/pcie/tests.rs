use super::*;
use core::cell::Cell;

const host_id: u32 = 0x29c0_8086;
const bus_zero: u32 = pci::selector | (5 << 11) | (3 << 8);

#[test]
fn q35_requires_agreement_between_decode_firmware_and_selector() {
    let mut mcfg = acpi::configuration_space {
        count: 1,
        truncated: false,
        allocations: [acpi::configuration_allocation::default(); acpi::max_allocations],
    };
    mcfg.allocations[0].base = q35_base;
    mcfg.allocations[0].end_bus = 255;
    let allowed =
        |space: &acpi::configuration_space, address| page(space, address, host_id, q35_base | 1);
    assert_eq!(allowed(&mcfg, bus_zero), Ok(q35_base + 0x2b000));
    for address in [
        0,
        0xff00,
        bus_zero | 4,
        bus_zero | 0x10000,
        bus_zero | 1 << 29,
    ] {
        assert!(allowed(&mcfg, address).is_err());
    }
    for decode in [q35_base, q35_base | 3, 0xffff_ffff_0000_0000 | q35_base | 1] {
        assert!(page(&mcfg, bus_zero, host_id, decode).is_err());
    }
    for change in 0..6 {
        let mut changed = mcfg;
        match change {
            0 => changed.count = 2,
            1 => changed.truncated = true,
            2 => changed.allocations[0].segment = 1,
            3 => changed.allocations[0].base = 0,
            4 => changed.allocations[0].start_bus = 1,
            _ => changed.allocations[0].end_bus = 254,
        }
        assert!(allowed(&changed, bus_zero).is_err());
    }
}

struct device {
    f: pci::pci_function,
    words: [u32; 1024],
}

impl device {
    fn new() -> Self {
        let mut f = pci::pci_function {
            address: bus_zero,
            vendor: 0x1002,
            device: 0x1586,
            class: 0x0300_0001,
            header: 0,
            multifunction: false,
            regions: [pci::pci_region::default(); 6],
            sizing: pci::pci_sizing::declined,
            capabilities: [pci::pci_capability::default(); pci::max_capabilities],
            capability_count: 1,
            chain: pci::pci_chain::complete,
        };
        f.capabilities[0] = pci::pci_capability {
            id: 0x10,
            offset: 0x40,
        };
        f.regions[0] = pci::pci_region {
            base: 1 << 36,
            length: 0,
            wide: true,
            prefetchable: true,
        };
        let mut words = [0; 1024];
        words[0] = 0x1586_1002;
        words[1] = 1 << 20;
        words[2] = f.class;
        words[4] = 12;
        words[5] = 16;
        words[13] = 0x40;
        words[16] = 0x10;
        words[64] = 0x10015;
        words[65] = 0x1ff00 << 4;
        words[66] = (16 << 8) | 0x20;
        Self { f, words }
    }
    fn sample(&self) -> result<observation> {
        inspect(&self.f, &|at| Some(self.words[at as usize / 4]))
    }
    fn interrupt_device() -> Self {
        let mut d = Self::new();
        d.words[64] = 0;
        d.f.class = 0x0200_0001;
        d.words[2] = d.f.class;
        d.f.sizing = pci::pci_sizing::measured;
        d.f.regions[0].length = 4096;
        d.f.capabilities[1] = pci::pci_capability {
            id: 0x11,
            offset: 0x80,
        };
        d.f.capability_count = 2;
        d.words[16] |= 0x8000;
        d.words[32] = (64 << 16) | 0x11;
        d.words[33] = 0;
        d.words[34] = 4080;
        d
    }
}

#[test]
fn selected_64_gib_is_not_a_measured_assignment() {
    let d = device::new();
    let got = d.sample().unwrap();
    assert_eq!(got.headers, 1);
    assert_eq!(
        got.apertures[0],
        Some(aperture {
            supported_sizes: 0x1ff00,
            programmed_encoding: 16
        })
    );
    assert_eq!(d.f.regions[0].length, 0);
}

#[test]
fn two_distinct_bars_have_independent_selections() {
    let mut d = device::new();
    d.f.regions[2] = pci::pci_region {
        base: 0xe000_0000,
        length: 0,
        wide: false,
        prefetchable: false,
    };
    d.words[6] = 0xe000_0000;
    d.words[66] = 0x1040;
    d.words[67] = 0x1fe << 4;
    d.words[68] = 0x802;
    assert_eq!(
        d.sample().unwrap().apertures[2]
            .unwrap()
            .programmed_encoding,
        8
    );
    d.words[68] = 0x800;
    assert_eq!(d.sample(), Err("rebar_assignment"));
}

#[test]
fn no_aliases_reserved_controls_unsupported_or_unstable_sizes() {
    for (i, invalid) in [
        (65, 0),
        (65, 1),
        (66, 0),
        (66, 0x1021),
        (66, 0x1026),
        (66, 0x1027),
        (66, 0x1c20),
        (66, 0x2020),
        (66, 0x1120),
        (66, 0x1028),
        (4, 13),
        (5, 1),
        (13, 0),
    ] {
        let mut d = device::new();
        d.words[i] = invalid;
        assert!(d.sample().is_err(), "{i} {invalid:x}");
    }
    let mut d = device::new();
    d.f.sizing = pci::pci_sizing::measured;
    d.f.regions[0].length = 1 << 35;
    assert_eq!(d.sample(), Err("rebar_assignment"));
    d.f.regions[0].length = 1 << 36;
    assert!(d.sample().is_ok());
    let d = device::new();
    let changed = Cell::new(false);
    assert_eq!(
        inspect(&d.f, &|at| {
            if at == 0x108 && changed.replace(true) {
                Some(0xf20)
            } else {
                Some(d.words[at as usize / 4])
            }
        }),
        Err("unstable")
    );
}

#[test]
fn malformed_tails_do_not_publish_a_valid_prefix() {
    for next in [0x80u32, 0x100, 0x104, 0x108, 0x119, 0xffc] {
        let mut d = device::new();
        d.words[64] |= next << 20;
        assert!(d.sample().is_err());
    }
    let mut d = device::new();
    d.words[64] |= 0x140 << 20;
    d.words[80] = 0x10015;
    assert_eq!(d.sample(), Err("rebar_header"));
    d.words[80] = 0x10001;
    assert!(d.sample().is_ok());
    for i in 64..129 {
        d.words[i] = 0x10001 | (((i + 1) * 4) as u32) << 20;
    }
    assert_eq!(d.sample(), Err("extended_chain"));
}

#[test]
fn msix_checks_all_vectors_and_rounds_pending_bits_to_qwords() {
    let mut d = device::interrupt_device();
    let v = d.sample().unwrap().msix.unwrap();
    assert_eq!(v.count, 65);
    assert!(!v.enabled && !v.masked);
    d.words[34] = 4088;
    assert_eq!(d.sample(), Err("msix_extent"));
    d.words[34] = 1024;
    assert_eq!(d.sample(), Err("msix_overlap"));
    d.words[34] = 1040;
    assert!(d.sample().is_ok());
    d.words[33] = 1;
    assert_eq!(d.sample(), Err("bar"));
    d.words[33] = 0xffff_fff8;
    assert_eq!(d.sample(), Err("msix_extent"));
    d.words[33] = 0;
    d.f.sizing = pci::pci_sizing::declined;
    assert_eq!(d.sample(), Err("msix_extent"));
}

#[test]
fn a_display_can_report_rebar_without_authorizing_an_unmeasured_msix_table() {
    let mut d = device::new();
    d.f.capabilities[1] = pci::pci_capability {
        id: 0x11,
        offset: 0x80,
    };
    d.f.capability_count = 2;
    d.words[16] |= 0x8000;
    d.words[32] = 0x11;
    let state = d.sample().unwrap();
    assert!(state.msix.is_none() && state.msix_unmeasured);
    assert_eq!(state.apertures[0].unwrap().programmed_encoding, 16);
}

#[test]
fn one_function_cannot_publish_aliases_or_substitute_a_second_observation() {
    let mut d = device::new();
    d.words[66] = 0x1040;
    d.words[67] = 0x1fe << 4;
    d.words[68] = 0x802;
    d.words[6] = 12;
    d.words[7] = 16;
    d.f.regions[2] = d.f.regions[0];
    assert_eq!(d.sample(), Err("rebar_overlap"));
    let mut d = device::new();
    d.words[64] |= 0x120 << 20;
    d.words[72] = 0x10001;
    for offset in [4, 0x2c, 0x120] {
        let seen = Cell::new(false);
        assert_eq!(
            inspect(&d.f, &|at| {
                let value = d.words[at as usize / 4];
                if at == offset && seen.replace(true) {
                    Some(value ^ 2)
                } else {
                    Some(value)
                }
            }),
            Err("unstable")
        );
    }
}
