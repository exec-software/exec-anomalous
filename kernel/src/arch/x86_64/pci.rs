//! Bounded PCI enumeration for segment zero, per
//! [ADR 0390](../../../../docs/adr/0390-enumerate-pci-devices-and-size-their-regions.md).
//!
//! This reports what is present and how large its regions are. It grants no
//! access, maps nothing, enables no bus mastering and makes no device usable.
//! A description is information, never authority.
//!
//! This is the first code in the tree permitted to write PCI configuration
//! state, which base address register sizing requires. Sizing runs only with
//! memory and I/O decode disabled, and restores both the register and the
//! command register on every path including an early return.
//!
//! No consumer exists yet; ADR 0390 establishes the mechanism ahead of the
//! mapping, DMA and interrupt-routing boundaries that a driver also needs.
#![allow(dead_code)]
// ADR 0406. A separate resource ledger. No device backend is installed.
#[cfg(any(test, feature = "platform_probe"))]
pub(super) mod aperture;

/// A fully formed, aligned configuration address carries this enable bit.
pub(super) const selector: u32 = 0x8000_0000;

/// Type-zero functions implement six base address registers; a bridge implements two.
pub(super) const max_regions: usize = 6;

/// A malformed or hostile capability chain terminates at this bound.
pub(super) const max_capabilities: usize = 48;

const offset_identity: u32 = 0x00;
const offset_command: u32 = 0x04;
const offset_class: u32 = 0x08;
const offset_header: u32 = 0x0c;
const offset_region_0: u32 = 0x10;
const offset_capability_pointer: u8 = 0x34;

const command_io_decode: u32 = 1 << 0;
const command_memory_decode: u32 = 1 << 1;
const status_capability_list: u32 = 1 << (16 + 4);

/// A capability may not live inside the predefined header.
const first_capability_offset: u8 = 0x40;

const region_is_io: u32 = 1 << 0;
const region_type_mask: u32 = 0b110;
const region_type_64: u32 = 0b100;
const region_prefetchable: u32 = 1 << 3;
const region_memory_mask: u32 = 0xffff_fff0;

const class_display: u32 = 0x03;

/// The architectural ceiling on an x86-64 physical address.
const physical_address_bits: u32 = 52;

/// One implemented memory region. An I/O region, a zero-length region and a
/// region whose length is not a power of two are all recorded as absent.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct pci_region {
    pub base: u64,
    pub length: u64,
    pub wide: bool,
    pub prefetchable: bool,
}

impl pci_region {
    pub fn present(&self) -> bool {
        self.length != 0
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct pci_capability {
    pub id: u8,
    pub offset: u8,
}

/// Why a function's regions carry no measured length.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum pci_sizing {
    /// Lengths below were measured.
    measured,
    /// Sizing was declined. The bases are the firmware's; lengths are zero.
    declined,
}

/// Why a capability chain stopped. A chain that did not end at zero is
/// reported so a caller never treats a truncated list as complete.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum pci_chain {
    /// The chain terminated at offset zero.
    complete,
    /// The function reports no capability list.
    absent,
    /// The chain looped, exceeded the bound, or named a rejected offset.
    malformed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct pci_function {
    pub address: u32,
    pub vendor: u16,
    pub device: u16,
    /// Class, subclass, programming interface and revision, as read.
    pub class: u32,
    pub header: u8,
    pub multifunction: bool,
    pub regions: [pci_region; max_regions],
    pub sizing: pci_sizing,
    pub capabilities: [pci_capability; max_capabilities],
    pub capability_count: u8,
    pub chain: pci_chain,
}

impl pci_function {
    pub fn class_code(&self) -> u32 {
        self.class >> 24
    }

    pub fn capability(&self, id: u8) -> Option<pci_capability> {
        self.capabilities[..usize::from(self.capability_count)]
            .iter()
            .copied()
            .find(|entry| entry.id == id)
    }
}

/// What one enumeration pass observed.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct pci_scan {
    pub functions: u16,
    pub measured: u16,
    pub declined: u16,
    pub malformed_chains: u16,
    /// Functions whose identity changed between the first and last read.
    pub unstable: u16,
}

fn present(identity: u32) -> bool {
    !matches!(identity & 0xffff, 0 | 0xffff)
}

fn region_count(header: u8) -> usize {
    match header & 0x7f {
        0 => max_regions,
        1 => 2,
        _ => 0,
    }
}

/// A display controller owns the framebuffer Threshold set and left active.
/// Disabling its decode to size a register removes the console, so this
/// declines the whole class. That is a superset of the inherited framebuffer's
/// own function and is checkable without knowing which adapter drives scanout,
/// which the tree cannot yet establish.
fn sizable(class: u32) -> bool {
    class >> 24 != class_display
}

/// Decode one region from its live value and its sized readback.
///
/// `low` and `size_low` are the register itself. `high` and `size_high` are
/// the following register, used only for a 64-bit region.
fn decode_region(low: u32, size_low: u32, high: u32, size_high: u32) -> pci_region {
    if low & region_is_io != 0 {
        return pci_region::default();
    }
    let wide = low & region_type_mask == region_type_64;
    let masked = u64::from(size_low & region_memory_mask);
    // An unimplemented register reads back zero in every writable bit. Test
    // that before widening, or a 32-bit absent region measures as four GiB.
    let implemented = if wide {
        masked | (u64::from(size_high) << 32) != 0
    } else {
        masked != 0
    };
    if !implemented {
        return pci_region::default();
    }
    let (base, size) = if wide {
        (
            u64::from(low & region_memory_mask) | (u64::from(high) << 32),
            masked | (u64::from(size_high) << 32),
        )
    } else {
        (
            u64::from(low & region_memory_mask),
            masked | 0xffff_ffff_0000_0000,
        )
    };
    if size == u64::MAX {
        return pci_region::default();
    }
    let length = (!size).wrapping_add(1);
    if length == 0 || !length.is_power_of_two() {
        return pci_region::default();
    }
    // A base address register is naturally aligned to its own size. A base
    // that is not is a register the firmware left inconsistent, and must
    // never reach a mapping. An unassigned register with a zero base passes.
    if base & (length - 1) != 0 {
        return pci_region::default();
    }
    // x86-64 physical addresses are at most 52 bits. A base above that is a
    // device that stopped responding mid-read and returned all ones for the
    // upper register, not a region any platform routes. Note that such a base
    // can still be naturally aligned, so the rule above does not cover it.
    if base >= 1 << physical_address_bits {
        return pci_region::default();
    }
    pci_region {
        base,
        length,
        wide,
        prefetchable: low & region_prefetchable != 0,
    }
}

fn configuration_byte(dword: u32, offset: u8) -> u8 {
    (dword >> ((offset & 3) * 8)) as u8
}

/// Walk the capability chain. Bounded, loop-free and alignment-checked, so a
/// malformed chain terminates rather than spinning.
fn capabilities(
    read: &mut impl FnMut(u32) -> u32,
    address: u32,
    status: u32,
) -> ([pci_capability; max_capabilities], u8, pci_chain) {
    let mut entries = [pci_capability::default(); max_capabilities];
    if status & status_capability_list == 0 {
        return (entries, 0, pci_chain::absent);
    }
    let mut seen = [0u64; 4];
    let mut offset = configuration_byte(
        read(address | u32::from(offset_capability_pointer & 0xfc)),
        offset_capability_pointer,
    );
    let mut count = 0usize;
    loop {
        if offset == 0 {
            return (entries, count as u8, pci_chain::complete);
        }
        if offset < first_capability_offset || offset & 3 != 0 || count == max_capabilities {
            return (entries, count as u8, pci_chain::malformed);
        }
        let slot = usize::from(offset) / 64;
        let bit = 1u64 << (u32::from(offset) % 64);
        if seen[slot] & bit != 0 {
            return (entries, count as u8, pci_chain::malformed);
        }
        seen[slot] |= bit;
        let dword = read(address | u32::from(offset));
        entries[count] = pci_capability {
            id: dword as u8,
            offset,
        };
        count += 1;
        offset = (dword >> 8) as u8;
    }
}

/// Measure one region pair. Decode must already be disabled.
fn measure(
    read: &mut impl FnMut(u32) -> u32,
    write: &mut impl FnMut(u32, u32),
    address: u32,
    index: usize,
) -> (pci_region, bool) {
    let register = address | (offset_region_0 + (index as u32) * 4);
    let low = read(register);
    let wide = low & region_is_io == 0 && low & region_type_mask == region_type_64;
    if wide && index + 1 >= max_regions {
        // A 64-bit region cannot occupy the last register.
        return (pci_region::default(), false);
    }
    let upper = register + 4;
    let high = if wide { read(upper) } else { 0 };

    write(register, u32::MAX);
    let size_low = read(register);
    write(register, low);
    let size_high = if wide {
        write(upper, u32::MAX);
        let value = read(upper);
        write(upper, high);
        value
    } else {
        0
    };

    (decode_region(low, size_low, high, size_high), wide)
}

/// Enumerate segment zero, handing each present function to `visit` in turn.
///
/// One description lives on the stack at a time; nothing accumulates.
pub(super) fn enumerate(
    mut read: impl FnMut(u32) -> u32,
    mut write: impl FnMut(u32, u32),
    mut visit: impl FnMut(&pci_function),
) -> pci_scan {
    let mut scan = pci_scan::default();
    for slot in 0..(256 * 32) {
        let base = selector | (slot << 11);
        let first = read(base | offset_identity);
        if !present(first) {
            continue;
        }
        let root_header = read(base | offset_header);
        let functions = if root_header & 0x0080_0000 != 0 { 8 } else { 1 };
        for function in 0..functions {
            let address = base | (function << 8);
            let identity = if function == 0 {
                first
            } else {
                read(address | offset_identity)
            };
            if !present(identity) {
                continue;
            }
            let class = read(address | offset_class);
            let header_dword = if function == 0 {
                root_header
            } else {
                read(address | offset_header)
            };
            let header = (header_dword >> 16) as u8;
            let command = read(address | offset_command);

            let (capabilities, capability_count, chain) = capabilities(&mut read, address, command);

            let mut regions = [pci_region::default(); max_regions];
            let count = region_count(header);
            let sizing = if sizable(class) && count != 0 {
                // Decode off for the whole measurement, then restored. A
                // register reading all ones with decode enabled responds at an
                // arbitrary address.
                // The upper half of this dword is the status register, whose
                // error bits are write-1-to-clear. Write zeros there so
                // disabling decode never clears a bit the firmware set.
                write(
                    address | offset_command,
                    (command & 0xffff) & !(command_memory_decode | command_io_decode),
                );
                let mut index = 0;
                while index < count {
                    let (region, wide) = measure(&mut read, &mut write, address, index);
                    regions[index] = region;
                    index += if wide { 2 } else { 1 };
                }
                write(address | offset_command, command & 0xffff);
                pci_sizing::measured
            } else {
                let mut index = 0;
                while index < count {
                    let register = address | (offset_region_0 + (index as u32) * 4);
                    let low = read(register);
                    let wide = low & region_is_io == 0 && low & region_type_mask == region_type_64;
                    if low & region_is_io == 0 {
                        let high = if wide && index + 1 < max_regions {
                            read(register + 4)
                        } else {
                            0
                        };
                        regions[index] = pci_region {
                            base: u64::from(low & region_memory_mask) | (u64::from(high) << 32),
                            length: 0,
                            wide,
                            prefetchable: low & region_prefetchable != 0,
                        };
                    }
                    index += if wide { 2 } else { 1 };
                }
                pci_sizing::declined
            };

            // Reject a function that disappeared or changed during the read.
            if read(address | offset_identity) != identity {
                scan.unstable = scan.unstable.saturating_add(1);
                continue;
            }

            let described = pci_function {
                address,
                vendor: identity as u16,
                device: (identity >> 16) as u16,
                class,
                header,
                multifunction: header_dword & 0x0080_0000 != 0,
                regions,
                sizing,
                capabilities,
                capability_count,
                chain,
            };
            scan.functions = scan.functions.saturating_add(1);
            match sizing {
                pci_sizing::measured => scan.measured = scan.measured.saturating_add(1),
                pci_sizing::declined => scan.declined = scan.declined.saturating_add(1),
            }
            if chain == pci_chain::malformed {
                scan.malformed_chains = scan.malformed_chains.saturating_add(1);
            }
            visit(&described);
        }
    }
    scan
}

/// Read a configuration dword while the single-processor scan owns CF8.
/// Each read selects its own dword. The scan restores the original latch.
#[cfg(not(test))]
pub(super) fn read_config(address: u32, offset: u8) -> u32 {
    use core::arch::asm;
    let register = address | u32::from(offset & !3);
    let value: u32;
    // SAFETY: Only used under scan's exclusive selector claim, with a
    // mechanism-one selector obtained from the bus-zero enumerator.
    unsafe {
        asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") register, options(nostack, preserves_flags));
        asm!("in eax, dx", in("dx") 0xcfcu16, out("eax") value, options(nostack, preserves_flags));
    }
    value
}

#[cfg(not(test))]
pub(super) fn scan(visit: impl FnMut(&pci_function)) -> pci_scan {
    use core::arch::asm;
    // SAFETY: Runs on the single boot processor with interrupts masked, before
    // any other processor starts and with the kernel-wide selector claim held,
    // so no competing user observes a torn latch. The latch at CF8 is saved
    // and restored around the pass. Configuration data writes are confined to
    // the sizing protocol in `measure` and the decode disable around it, both
    // of which restore the original value.
    unsafe {
        let before: u32;
        asm!("in eax, dx", in("dx") 0xcf8u16, out("eax") before, options(nostack, preserves_flags));
        let scan = enumerate(
            |register| read_config(register, 0),
            |address, value| {
                asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") address, options(nostack, preserves_flags));
                asm!("out dx, eax", in("dx") 0xcfcu16, in("eax") value, options(nostack, preserves_flags));
            },
            visit,
        );
        asm!("out dx, eax", in("dx") 0xcf8u16, in("eax") before, options(nostack, preserves_flags));
        scan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::RefCell;

    const target: u32 = selector | (0x10 << 11);

    /// One configuration space that answers reads and models the sizing
    /// protocol: writing all ones to a base address register makes it read
    /// back that register's implemented-bit mask.
    struct space {
        words: [u32; 64],
        sizes: [u32; max_regions],
        command_writes: [u32; 8],
        command_write_count: usize,
        region_writes: usize,
        identity_reads: usize,
        /// Identity returned after the first read, when set.
        identity_after: Option<u32>,
    }

    impl space {
        fn new(class: u32, header: u32) -> Self {
            let mut words = [0; 64];
            words[0] = 0x1041_1af4;
            words[1] = 0x0000_0007;
            words[2] = class;
            words[3] = header;
            Self {
                words,
                sizes: [0; max_regions],
                command_writes: [0; 8],
                command_write_count: 0,
                region_writes: 0,
                identity_reads: 0,
                identity_after: None,
            }
        }

        fn region(&mut self, index: usize, low: u32, size: u32) -> &mut Self {
            self.words[4 + index] = low;
            self.sizes[index] = size;
            self
        }

        fn word(&mut self, offset: u8, value: u32) -> &mut Self {
            self.words[usize::from(offset) / 4] = value;
            self
        }

        fn capability_list(&mut self, pointer: u8) -> &mut Self {
            self.words[1] |= status_capability_list;
            self.words[usize::from(offset_capability_pointer) / 4] = u32::from(pointer);
            self
        }

        fn read(&mut self, address: u32) -> u32 {
            if address & !255 != target {
                return u32::MAX;
            }
            let index = usize::from((address & 255) as u8) / 4;
            if index == 0 {
                self.identity_reads += 1;
                if self.identity_reads > 1 {
                    if let Some(changed) = self.identity_after {
                        return changed;
                    }
                }
            }
            self.words[index]
        }

        fn write(&mut self, address: u32, value: u32) {
            assert_eq!(
                address & !255,
                target,
                "a write escaped the target function"
            );
            let index = usize::from((address & 255) as u8) / 4;
            if index == 1 {
                assert!(
                    value & 0xffff_0000 == 0,
                    "a command write set a write-1-to-clear status bit"
                );
                if self.command_write_count < self.command_writes.len() {
                    self.command_writes[self.command_write_count] = value;
                }
                self.command_write_count += 1;
                return;
            }
            assert!(
                (4..4 + max_regions).contains(&index),
                "write outside the sizing protocol"
            );
            self.region_writes += 1;
            self.words[index] = if value == u32::MAX {
                self.sizes[index - 4]
            } else {
                value
            };
        }
    }

    /// Run one pass and return the single described function with the space.
    fn single(mut built: space) -> (pci_function, space, pci_scan) {
        let cell = RefCell::new(core::mem::replace(&mut built, space::new(0, 0)));
        let mut seen: Option<pci_function> = None;
        let scan = enumerate(
            |address| cell.borrow_mut().read(address),
            |address, value| cell.borrow_mut().write(address, value),
            |function| {
                assert!(seen.is_none(), "more than one function was described");
                seen = Some(*function);
            },
        );
        let result = seen.expect("no function was described");
        (result, cell.into_inner(), scan)
    }

    fn storage() -> space {
        space::new(0x0106_0001, 0)
    }

    #[test]
    fn an_absent_bus_is_read_once_per_slot_and_describes_nothing() {
        let mut reads = 0;
        let scan = enumerate(
            |address| {
                assert_eq!(address, selector | (reads << 11));
                reads += 1;
                u32::MAX
            },
            |_, _| panic!("an absent device was written to"),
            |_| panic!("an absent device was described"),
        );
        assert_eq!(reads, 8192);
        assert_eq!(scan, pci_scan::default());
    }

    #[test]
    fn a_thirty_two_bit_region_reports_its_measured_length() {
        let mut built = storage();
        built.region(0, 0xfeb1_0000, 0xffff_e000);
        let (function, _, scan) = single(built);
        assert_eq!(function.sizing, pci_sizing::measured);
        assert_eq!(
            function.regions[0],
            pci_region {
                base: 0xfeb1_0000,
                length: 0x2000,
                wide: false,
                prefetchable: false,
            }
        );
        assert_eq!(scan.measured, 1);
        assert_eq!(scan.functions, 1);
    }

    #[test]
    fn a_sixty_four_bit_region_spans_two_registers_and_consumes_the_upper_one() {
        let mut built = storage();
        built.region(0, 0xe000_000c, 0xffff_0000);
        built.region(1, 0x0000_0001, 0xffff_ffff);
        built.region(2, 0xfeb0_0000, 0xffff_f000);
        let (function, _, _) = single(built);
        assert_eq!(
            function.regions[0],
            pci_region {
                base: 0x1_e000_0000,
                length: 0x1_0000,
                wide: true,
                prefetchable: true,
            }
        );
        // The upper half is not a region of its own.
        assert!(!function.regions[1].present());
        assert_eq!(function.regions[2].length, 0x1000);
    }

    #[test]
    fn an_io_region_an_unimplemented_one_and_a_non_power_of_two_are_all_absent() {
        let mut built = storage();
        built.region(0, 0x0000_c001, 0xffff_ffe1);
        built.region(1, 0x0000_0000, 0x0000_0000);
        built.region(2, 0xfeb0_0000, 0xffff_5000);
        let (function, _, _) = single(built);
        for index in 0..3 {
            assert!(
                !function.regions[index].present(),
                "region {index} was reported as present"
            );
        }
    }

    #[test]
    fn sizing_restores_every_register_and_the_command_word() {
        let mut built = storage();
        built.region(0, 0xfeb1_0000, 0xffff_e000);
        built.region(1, 0xe000_000c, 0xffff_0000);
        built.region(2, 0x0000_0001, 0xffff_ffff);
        let original = built.words;
        let (_, after, _) = single(built);
        assert_eq!(after.words, original, "a register was not restored");
        assert_eq!(after.command_write_count, 2, "decode was not restored once");
        assert_eq!(
            after.command_writes[0] & (command_memory_decode | command_io_decode),
            0,
            "decode was left enabled during sizing"
        );
        assert_eq!(after.command_writes[1], original[1] & 0xffff);
    }

    #[test]
    fn a_display_function_is_never_sized_and_keeps_its_firmware_base() {
        let mut built = space::new(0x0380_00d1, 0);
        built.region(0, 0xe000_000c, 0xffff_0000);
        built.region(1, 0x0000_0001, 0xffff_ffff);
        built.region(2, 0xfeb0_0000, 0xffff_f000);
        let (function, after, scan) = single(built);
        assert_eq!(function.sizing, pci_sizing::declined);
        assert_eq!(after.region_writes, 0, "a display register was written");
        assert_eq!(after.command_write_count, 0, "display decode was disabled");
        assert_eq!(function.regions[0].base, 0x1_e000_0000);
        assert_eq!(function.regions[0].length, 0);
        assert_eq!(function.regions[2].base, 0xfeb0_0000);
        assert_eq!(scan.declined, 1);
        assert_eq!(scan.measured, 0);
    }

    #[test]
    fn a_bridge_exposes_two_regions_and_an_unknown_header_exposes_none() {
        assert_eq!(region_count(0), max_regions);
        assert_eq!(region_count(0x80), max_regions);
        assert_eq!(region_count(1), 2);
        assert_eq!(region_count(0x81), 2);
        assert_eq!(region_count(2), 0);
        let mut built = space::new(0x0604_0000, 0x0001_0000);
        built.region(0, 0xfeb0_0000, 0xffff_f000);
        built.region(2, 0xfec0_0000, 0xffff_f000);
        let (function, _, _) = single(built);
        assert_eq!(function.regions[0].length, 0x1000);
        assert!(
            !function.regions[2].present(),
            "a bridge exposed a third region"
        );
    }

    #[test]
    fn a_terminating_capability_chain_is_complete_and_searchable() {
        let mut built = storage();
        built.capability_list(0x40);
        built.word(0x40, 0x5c_09);
        built.word(0x5c, 0x70_09);
        built.word(0x70, 0x00_11);
        let (function, _, scan) = single(built);
        assert_eq!(function.chain, pci_chain::complete);
        assert_eq!(function.capability_count, 3);
        assert_eq!(
            function.capability(0x09),
            Some(pci_capability {
                id: 0x09,
                offset: 0x40
            })
        );
        assert_eq!(
            function.capability(0x11),
            Some(pci_capability {
                id: 0x11,
                offset: 0x70
            })
        );
        assert_eq!(function.capability(0x10), None);
        assert_eq!(scan.malformed_chains, 0);
    }

    #[test]
    fn no_capability_list_bit_means_the_pointer_is_not_followed() {
        let mut built = storage();
        built.word(0x34, 0x40);
        built.word(0x40, 0x00_09);
        let (function, _, _) = single(built);
        assert_eq!(function.chain, pci_chain::absent);
        assert_eq!(function.capability_count, 0);
        assert_eq!(function.capability(0x09), None);
    }

    #[test]
    fn a_looping_chain_terminates_as_malformed() {
        let mut built = storage();
        built.capability_list(0x40);
        built.word(0x40, 0x5c_09);
        built.word(0x5c, 0x40_10);
        let (function, _, scan) = single(built);
        assert_eq!(function.chain, pci_chain::malformed);
        assert_eq!(function.capability_count, 2);
        assert_eq!(scan.malformed_chains, 1);
    }

    #[test]
    fn a_self_referential_chain_terminates_as_malformed() {
        let mut built = storage();
        built.capability_list(0x40);
        built.word(0x40, 0x40_09);
        let (function, _, _) = single(built);
        assert_eq!(function.chain, pci_chain::malformed);
        assert_eq!(function.capability_count, 1);
    }

    #[test]
    fn an_offset_inside_the_predefined_header_is_rejected() {
        for pointer in [0x04u8, 0x34, 0x3c] {
            let mut built = storage();
            built.capability_list(pointer);
            let (function, _, _) = single(built);
            assert_eq!(function.chain, pci_chain::malformed);
            assert_eq!(function.capability_count, 0);
        }
    }

    #[test]
    fn an_unaligned_offset_is_rejected() {
        for pointer in [0x41u8, 0x42, 0x43] {
            let mut built = storage();
            built.capability_list(pointer);
            let (function, _, _) = single(built);
            assert_eq!(function.chain, pci_chain::malformed);
            assert_eq!(function.capability_count, 0);
        }
    }

    #[test]
    fn a_chain_filling_every_legal_offset_is_complete_at_the_bound() {
        // Offsets 0x40 through 0xfc, dword aligned and distinct, are exactly
        // `max_capabilities` entries. The configuration space holds no more,
        // so a longer chain must repeat an offset and is caught as a loop
        // first. The count bound is therefore defensive, not load-bearing --
        // but it is what keeps a chain terminating if either the space or the
        // alignment rule ever widens.
        let mut built = storage();
        built.capability_list(0x40);
        let mut offset = 0x40u8;
        loop {
            let next = offset.checked_add(4).filter(|value| *value != 0);
            built.word(offset, u32::from(next.unwrap_or(0)) << 8 | 0x09);
            match next {
                Some(value) => offset = value,
                None => break,
            }
        }
        let (function, _, scan) = single(built);
        assert_eq!(function.capability_count as usize, max_capabilities);
        assert_eq!(function.chain, pci_chain::complete);
        assert_eq!(function.capabilities[max_capabilities - 1].offset, 0xfc);
        assert_eq!(scan.malformed_chains, 0);
    }

    #[test]
    fn a_function_that_changes_identity_is_discarded() {
        let mut built = storage();
        built.region(0, 0xfeb1_0000, 0xffff_e000);
        built.identity_after = Some(0xffff_ffff);
        let cell = RefCell::new(built);
        let scan = enumerate(
            |address| cell.borrow_mut().read(address),
            |address, value| cell.borrow_mut().write(address, value),
            |_| panic!("an unstable function was described"),
        );
        assert_eq!(scan.unstable, 1);
        assert_eq!(scan.functions, 0);
        let after = cell.into_inner();
        assert_eq!(
            after.command_write_count, 2,
            "decode was left disabled on the discard path"
        );
        assert_eq!(after.words[4], 0xfeb1_0000, "a register was left all ones");
    }

    #[test]
    fn a_multifunction_header_describes_every_present_function() {
        let base = selector | (0x20 << 11);
        let described = RefCell::new([0u32; 8]);
        let count = RefCell::new(0usize);
        let scan = enumerate(
            |address| {
                if address & !0x7ff != base {
                    return u32::MAX;
                }
                let function = (address >> 8) & 7;
                // Functions zero, one and five are present.
                if !matches!(function, 0 | 1 | 5) {
                    return u32::MAX;
                }
                match address & 255 {
                    0 => 0x1041_1af4 + function,
                    4 => 0x0000_0007,
                    8 => 0x0106_0001,
                    12 => 0x0080_0000,
                    _ => 0,
                }
            },
            |_, _| {},
            |function| {
                let mut slot = count.borrow_mut();
                described.borrow_mut()[*slot] = function.address;
                *slot += 1;
                assert!(function.multifunction);
            },
        );
        assert_eq!(scan.functions, 3);
        assert_eq!(*count.borrow(), 3);
        assert_eq!(
            described.borrow()[..3],
            [base, base | (1 << 8), base | (5 << 8)]
        );
    }

    #[test]
    fn a_single_function_header_hides_the_other_seven() {
        let base = selector | (0x30 << 11);
        let mut described = 0;
        let scan = enumerate(
            |address| {
                if address & !0x7ff != base || (address >> 8) & 7 != 0 {
                    return u32::MAX;
                }
                match address & 255 {
                    0 => 0x1041_1af4,
                    4 => 0x0000_0007,
                    8 => 0x0106_0001,
                    12 => 0x0000_0000,
                    _ => 0,
                }
            },
            |_, _| {},
            |function| {
                described += 1;
                assert!(!function.multifunction);
            },
        );
        assert_eq!(scan.functions, 1);
        assert_eq!(described, 1);
    }

    #[test]
    fn a_region_decoded_in_isolation_matches_the_documented_rules() {
        // Thirty-two bit, four KiB.
        assert_eq!(
            decode_region(0xfeb0_0000, 0xffff_f000, 0, 0),
            pci_region {
                base: 0xfeb0_0000,
                length: 0x1000,
                wide: false,
                prefetchable: false
            }
        );
        // Unimplemented reads back all zeros.
        assert_eq!(decode_region(0, 0, 0, 0), pci_region::default());
        // All ones in the upper half puts the base above the length it
        // claims, so the alignment rule rejects it rather than reporting a
        // sixteen-byte region at an address no device decodes.
        assert_eq!(
            decode_region(0x0000_000c, 0xffff_ffff, u32::MAX, u32::MAX),
            pci_region::default()
        );
        // A base that is not naturally aligned to its length is rejected.
        assert_eq!(
            decode_region(0xfeb0_1000, 0xffff_0000, 0, 0),
            pci_region::default()
        );
        // A base above the architectural physical limit is rejected even
        // though it is aligned to the length it claims.
        assert_eq!(
            decode_region(0x0000_0004, 0xffff_f000, 0x0010_0000, u32::MAX),
            pci_region::default()
        );
        // The same length at an aligned base is accepted.
        assert_eq!(
            decode_region(0xfeb0_0000, 0xffff_0000, 0, 0),
            pci_region {
                base: 0xfeb0_0000,
                length: 0x1_0000,
                wide: false,
                prefetchable: false
            }
        );
        // An I/O region is never reported.
        assert_eq!(
            decode_region(0xc001, 0xffff_ffe1, 0, 0),
            pci_region::default()
        );
    }
}
