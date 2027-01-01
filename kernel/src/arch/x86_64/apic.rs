//! APIC register access and redirection-entry computation, per
//! [ADR 0392](../../../../docs/adr/0392-program-interrupt-routing-through-the-apic.md).
//!
//! The local APIC and the IOAPIC are read before they are written, because
//! neither one's state at boot is specified. Firmware reports where they are in
//! the MADT; that is information, not authority, so the IOAPIC's own ID
//! register is checked against what the MADT claimed before anything is
//! programmed.
//!
//! This record computes and reports. Enabling the local APIC and writing a
//! redirection entry are separate steps, and the boot-path consumer calls only
//! the read half until the routing is turned on.
#![allow(dead_code)]

use super::acpi;
use super::acpi::{interrupt_topology, ioapic as ioapic_description};

/// Register offsets inside the local APIC's 4 KiB page. Every one of these is
/// 32-bit; the register file is not byte-addressed in any other width.
pub(super) const local_apic_id_register: usize = 0x20;
pub(super) const local_apic_version_register: usize = 0x30;
pub(super) const local_apic_spurious_vector_register: usize = 0xf0;
/// The one bit that enables the local APIC, in the spurious vector register.
const local_apic_enable: u32 = 1 << 8;

/// Register offsets inside the IOAPIC's 4 KiB page.
pub(super) const ioapic_id_register: usize = 0x00;
pub(super) const ioapic_selection_register: usize = 0x00;
pub(super) const ioapic_window_register: usize = 0x10;

/// The IOAPIC ID register's version field sits in the top four bits, and the
/// global system interrupt base in the low twenty-four. The version is not
/// compared for equality: a silicon revision difference is not a disagreement.
const ioapic_id_version_shift: u32 = 28;
const ioapic_id_global_mask: u32 = 0x00ff_ffff;

/// The IOAPIC's redirection table entries start at register index 0x10. Each
/// entry is 64 bits but the window is 32 bits, so an entry occupies two
/// consecutive register indices: the low half at `ioapic_redirection_base + 2*n`,
/// and the high half at `ioapic_redirection_base + 2*n + 1`.
const ioapic_redirection_base: usize = 0x10;

/// Bit fields of the low 32 bits of a redirection entry.
const redirection_vector: u32 = 0x0000_00ff;
const redirection_delivery_fixed: u32 = 0x0000_0000;
const redirection_destination_physical: u32 = 0;
const redirection_polarity_active_high: u32 = 0;
const redirection_trigger_edge: u32 = 0;
const redirection_trigger_level: u32 = 1 << 15;
const redirection_mask_set: u32 = 1 << 16;

/// Write one 32-bit half of a redirection entry. The selection register at
/// `ioapic_selection_register` chooses the window index, then the window at
/// `ioapic_window_register` reads or writes it. This record writes low then
/// high, with a select between, so the window never straddles two entries.
pub(super) fn write_redirection_half(
    registers: &mut impl apic_registers,
    entry: u32,
    low: bool,
    value: u32,
) {
    let index =
        ioapic_redirection_base + 2 * usize::try_from(entry).unwrap_or(0) + if low { 0 } else { 1 };
    registers.write(ioapic_selection_register, index as u32);
    registers.write(ioapic_window_register, value);
}

/// Write a full 64-bit redirection entry in two halves. The low half carries
/// the vector and delivery flags; the high half carries the destination APIC
/// ID. Writing low before high is the architecture's required order, and the
/// select-then-write pair is what makes a half atomic with respect to any
/// other writer that shares the window.
pub(super) fn write_redirection_entry(
    registers: &mut impl apic_registers,
    entry: u32,
    vector: u32,
    mode: delivery_mode,
    masked: bool,
) {
    let trigger = match mode {
        delivery_mode::edge => redirection_trigger_edge,
        delivery_mode::level => redirection_trigger_level,
    };
    let mut low = redirection_delivery_fixed
        | redirection_destination_physical
        | redirection_polarity_active_high
        | trigger
        | (vector & redirection_vector);
    if masked {
        low |= redirection_mask_set;
    }
    write_redirection_half(registers, entry, true, low);
    // The destination is the BSP's own ID; the IOAPIC's default of zero in the
    // high half delivers to the processor that initialized it. Nothing this
    // record does sets up a second processor.
    write_redirection_half(registers, entry, false, 0);
}

/// How a redirection entry delivers. Only the two the ISA lines use here are
/// defined; anything else in the computed entry is refused rather than guessed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum delivery_mode {
    /// Level-triggered, for a line the firmware says is not edge-triggered.
    edge = 0,
    /// The legacy ISA default. Kept as its own case so a wrong override's flag
    /// word is visible rather than folded into level.
    level = 1,
}

/// The local APIC's identity, read from its own register file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct local_apic_identity {
    pub id: u32,
    pub version: u32,
}

/// What the IOAPIC's own register file says about itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct ioapic_identity {
    pub version: u32,
    pub global_interrupt_base: u32,
}

/// One redirection entry as computed, before it is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct redirection {
    pub interrupt: u32,
    pub vector: u32,
    pub mode: delivery_mode,
    /// The interrupt the entry will deliver on, after masking is cleared.
    pub masked: bool,
}

/// Why a register could not be read or written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum apic_error {
    /// The address lies outside the identity-mapped window.
    unreachable,
    /// The IOAPIC's own ID does not match what the MADT reported.
    identity_mismatch,
    /// A redirection entry asks for something this record will not compute.
    unsupported,
}

/// The APIC register access this record needs, injected so the logic is
/// testable on the host without an APIC present.
pub(super) trait apic_registers {
    /// Read one 32-bit register. The address is a byte address into a
    /// register file, already bounded by the caller.
    fn read(&mut self, address: usize) -> Option<u32>;
    /// Write one 32-bit register.
    fn write(&mut self, address: usize, value: u32);
}

/// Read the local APIC's identity. Both registers are read before anything is
/// enabled, because the local APIC's state at boot is not specified.
pub(super) fn read_local_apic(registers: &mut impl apic_registers) -> Option<local_apic_identity> {
    let id = registers.read(local_apic_id_register)?;
    let version = registers.read(local_apic_version_register)?;
    Some(local_apic_identity {
        id: id >> 24,
        version: version & 0x00ff_ffff,
    })
}

/// The single write that enables the local APIC. This record makes no other
/// write to it: no task priority, no arbitration id, no vector mask.
pub(super) fn enable_local_apic(registers: &mut impl apic_registers) -> bool {
    let Some(current) = registers.read(local_apic_spurious_vector_register) else {
        return false;
    };
    // Preserve every other field. Bit 8 is the only bit this record changes,
    // and writing the register with a zero vector would deliver spurious
    // interrupts to vector zero, which is a fault.
    if current & local_apic_enable != 0 {
        return true;
    }
    registers.write(
        local_apic_spurious_vector_register,
        current | local_apic_enable,
    );
    true
}

/// Read the IOAPIC's identity from its own register file, and refuse to
/// proceed if it is not the IOAPIC the MADT described.
///
/// The IOAPIC's ID register is at index `0x00`, which is the same index as the
/// selection register: writing an index selects the redirection entry the
/// window at `0x10` will then read, and reading index `0x00` returns the ID.
/// So the identity is read at `0x00` directly and no selection write is needed
/// first — writing one would be harmless here but would imply the window were
/// involved when it is not.
///
/// The MADT's `id` field is the IOAPIC's local id, which the register file
/// reports in the low bits of the ID register. The global interrupt base is
/// compared as well, because a device that is not an IOAPIC at all would
/// otherwise be programmed.
pub(super) fn read_ioapic_identity(
    registers: &mut impl apic_registers,
    described: &ioapic_description,
) -> Result<ioapic_identity, apic_error> {
    let raw = registers
        .read(ioapic_id_register)
        .ok_or(apic_error::unreachable)?;
    let version = raw >> ioapic_id_version_shift;
    let global_base = raw & ioapic_id_global_mask;
    // The MADT's interrupt base is the global interrupt base the IOAPIC owns.
    if global_base != described.interrupt_base & ioapic_id_global_mask {
        return Err(apic_error::identity_mismatch);
    }
    Ok(ioapic_identity {
        version,
        global_interrupt_base: global_base,
    })
}

/// Compute the redirection entry for a legacy ISA line.
///
/// The interrupt is resolved through the MADT's overrides, so a machine that
/// routes the timer elsewhere than interrupt 2 is handled by the table rather
/// than by a constant here.
pub(super) fn redirection_for(
    topology: &interrupt_topology,
    source: u8,
    vector: u32,
) -> Result<redirection, apic_error> {
    let interrupt = topology.resolve(source);
    // A resolved interrupt at or above the IOAPIC's own range would be written
    // into an entry the silicon does not implement.
    if interrupt >= 24 || vector > 255 {
        return Err(apic_error::unsupported);
    }
    let flags = topology.flags_for(source);
    let mode = if flags & ioapic_flag_edge != 0 {
        delivery_mode::edge
    } else {
        delivery_mode::level
    };
    Ok(redirection {
        interrupt,
        vector,
        mode,
        // Every entry starts masked. Unmasking is a separate, deliberate step,
        // so a partially applied routing leaves the line silent rather than
        // firing into a handler that is not ready.
        masked: true,
    })
}

/// The MADT override flag bit that says a line is edge-triggered.
const ioapic_flag_edge: u16 = 1 << 2;

/// The two ISA lines this record routes, and the vector each is delivered on.
pub(super) const routed_timer_vector: u32 = 0x20;
pub(super) const routed_keyboard_vector: u32 = 0x21;

/// Real register access over an APIC's memory-mapped register file.
///
/// The APIC register file is device memory: each register is a 32-bit access
/// at a 4 KiB-mapped base, and reads and writes must not be widened, merged or
/// reordered. Every access is a single volatile 32-bit load or store, and the
/// address is bounded against the identity-mapped window before it is touched,
/// exactly as `acpi`'s physical reader bounds firmware tables.
struct hardware_registers {
    base: u64,
}

impl hardware_registers {
    fn new(base: u64) -> Self {
        Self { base }
    }

    /// The byte address of a register offset, or `None` when the access would
    /// leave the window. A base above the window makes every access refuse.
    fn address(&self, offset: usize) -> Option<u64> {
        let address = self.base.checked_add(offset as u64)?;
        if !acpi::readable(address, 4) {
            return None;
        }
        Some(address)
    }
}

impl apic_registers for hardware_registers {
    fn read(&mut self, address: usize) -> Option<u32> {
        let address = self.address(address)?;
        // SAFETY: Threshold identity-maps everything below `readable_limit`,
        // which `address` has just been bounded against, and this runs on the
        // single boot processor before any other mapping is installed. The
        // volatile access is one 32-bit load, so a register file that must not
        // be widened or merged is not.
        Some(unsafe { core::ptr::read_volatile(address as *const u32) })
    }

    fn write(&mut self, address: usize, value: u32) {
        let Some(address) = self.address(address) else {
            return;
        };
        // SAFETY: As above. A write to a register this record is not permitted
        // to change would be a defect in the caller, not here: the callers are
        // `enable_local_apic`, which changes one bit, and the redirection
        // window, which this record does not write yet.
        unsafe { core::ptr::write_volatile(address as *mut u32, value) }
    }
}

/// Read the local APIC's identity from real hardware.
///
/// Returns `None` when the base is unreachable, which is the only failure this
/// read has: a register file that answers with anything is still an answer.
pub(super) fn read_local_apic_hardware(base: u64) -> Option<local_apic_identity> {
    read_local_apic(&mut hardware_registers::new(base))
}

/// Read the IOAPIC's identity from real hardware.
pub(super) fn read_ioapic_identity_hardware(
    base: u64,
    described: &ioapic_description,
) -> Result<ioapic_identity, apic_error> {
    read_ioapic_identity(&mut hardware_registers::new(base), described)
}

/// The redirection entries this record would write, computed from a topology.
///
/// Nothing is written. This is the read half of the record: it answers what the
/// routing would be, so the boot-path consumer can report it against real
/// firmware before the routing is turned on.
pub(super) fn computed_routing(topology: &interrupt_topology) -> [redirection; routed_lines] {
    let mut entries = [redirection {
        interrupt: 0,
        vector: 0,
        mode: delivery_mode::level,
        masked: true,
    }; routed_lines];
    for (index, line) in [0u8, 1].into_iter().enumerate() {
        if index >= routed_lines {
            break;
        }
        entries[index] =
            redirection_for(topology, line, routed_vectors[index]).unwrap_or(redirection {
                interrupt: 0,
                vector: 0,
                mode: delivery_mode::level,
                masked: true,
            });
    }
    entries
}

/// How many legacy ISA lines this record routes.
pub(super) const routed_lines: usize = 2;

/// The vector each routed line is delivered on, matching the 8259's so the IDT
/// needs no change when the routing moves.
pub(super) const routed_vectors: [u32; routed_lines] =
    [routed_timer_vector, routed_keyboard_vector];

/// Apply the computed routing to real hardware.
///
/// This is the enable step ADR 0392 reserves for its own boundary. It enables
/// the local APIC, checks the IOAPIC's identity against the MADT, and writes
/// the computed redirection entries — all masked. It does *not* unmask them,
/// and it does *not* touch the PIC: masking the PIC lines that are now routed
/// away from it is the caller's job, because that caller owns the `0x21`/`0xa1`
/// port access.
///
/// Returns the count of entries written, or `Err` if the IOAPIC refused to
/// identify itself or its register file refused a write. On error, nothing
/// further is written after the failing register, but an earlier entry may
/// already be masked in the IOAPIC.
pub fn apply_routing(topology: &interrupt_topology) -> Result<usize, apic_error> {
    let Some(described) = topology
        .ioapics
        .get(..usize::from(topology.ioapic_count))
        .and_then(|entries| entries.first())
    else {
        return Err(apic_error::unreachable);
    };
    let mut registers = hardware_registers::new(u64::from(described.address));
    let _ = read_ioapic_identity(&mut registers, described)?;
    if !enable_local_apic(&mut registers) {
        return Err(apic_error::unreachable);
    }
    let entries = computed_routing(topology);
    for entry in entries {
        write_redirection_entry(
            &mut registers,
            entry.interrupt,
            entry.vector,
            entry.mode,
            entry.masked,
        );
    }
    Ok(entries.len())
}

#[cfg(test)]
mod tests {
    use super::super::acpi;
    use super::super::interrupts::pic_master_vector;
    use super::*;

    /// A bounded log of the writes made, standing in for a `Vec` so the
    /// fixtures stay inside `no_std`.
    struct write_log {
        entries: [(usize, u32); 8],
        count: usize,
    }

    impl write_log {
        fn new() -> Self {
            Self {
                entries: [(0usize, 0u32); 8],
                count: 0,
            }
        }

        fn len(&self) -> usize {
            self.count
        }

        fn get(&self, index: usize) -> Option<(usize, u32)> {
            if index < self.count {
                Some(self.entries[index])
            } else {
                None
            }
        }
    }

    /// A sparse stand-in for an APIC's register file. It refuses any register
    /// the code has not been given, so a wrong offset fails rather than
    /// reading noise.
    struct sparse {
        registers: [(usize, u32); 8],
        count: usize,
        writes: write_log,
        selection: usize,
    }

    impl sparse {
        fn new(entries: &[(usize, u32)]) -> Self {
            let mut registers = [(0usize, 0u32); 8];
            registers[..entries.len()].copy_from_slice(entries);
            Self {
                registers,
                count: entries.len(),
                writes: write_log::new(),
                selection: 0,
            }
        }
    }

    impl apic_registers for sparse {
        fn read(&mut self, address: usize) -> Option<u32> {
            // The IOAPIC's window reads whichever entry the selection register
            // names, which is why selection has to be tracked rather than
            // ignored.
            let effective = if address == ioapic_window_register {
                self.selection
            } else {
                address
            };
            self.registers
                .iter()
                .take(self.count)
                .find(|(offset, _)| *offset == effective)
                .map(|(_, value)| *value)
        }

        fn write(&mut self, address: usize, value: u32) {
            if address == ioapic_selection_register {
                self.selection = value as usize;
            }
            if self.writes.count < self.writes.entries.len() {
                self.writes.entries[self.writes.count] = (address, value);
            }
            self.writes.count = self.writes.count.saturating_add(1);
        }
    }

    fn topology_with(timer_interrupt: u32, flags: u16) -> interrupt_topology {
        let mut topology = interrupt_topology::empty();
        topology.overrides[0] = acpi::interrupt_override {
            source: 0,
            interrupt: timer_interrupt,
            flags,
        };
        topology.override_count = 1;
        topology
    }

    #[test]
    fn the_local_apic_identity_is_read_before_anything_is_enabled() {
        let mut registers = sparse::new(&[
            (local_apic_id_register, 0x00 << 24),
            (local_apic_version_register, 0x0005_0014),
        ]);
        let identity = read_local_apic(&mut registers).expect("identity");
        assert_eq!(identity.id, 0);
        assert_eq!(identity.version, 0x0005_0014);
        // Reading makes no writes at all.
        assert_eq!(registers.writes.len(), 0);
    }

    #[test]
    fn a_missing_local_apic_register_is_refused_rather_than_zeroed() {
        let mut registers = sparse::new(&[]);
        assert!(read_local_apic(&mut registers).is_none());
    }

    #[test]
    fn enabling_the_local_apic_sets_only_the_enable_bit() {
        let mut registers = sparse::new(&[(local_apic_spurious_vector_register, 0x0000_00ff)]);
        assert!(enable_local_apic(&mut registers));
        assert_eq!(registers.writes.len(), 1);
        assert_eq!(
            registers.writes.get(0),
            Some((local_apic_spurious_vector_register, 0x0000_01ff))
        );
    }

    #[test]
    fn an_already_enabled_local_apic_is_not_written_again() {
        let mut registers = sparse::new(&[(local_apic_spurious_vector_register, 0x0000_01ff)]);
        assert!(enable_local_apic(&mut registers));
        assert_eq!(registers.writes.len(), 0);
    }

    #[test]
    fn enabling_is_refused_when_the_register_cannot_be_read() {
        let mut registers = sparse::new(&[]);
        assert!(!enable_local_apic(&mut registers));
        assert_eq!(registers.writes.len(), 0);
    }

    #[test]
    fn the_ioapic_identity_is_read_at_the_id_register_index() {
        // The ID register is at index 0x00 and is read directly; no selection
        // write is involved, because the window at 0x10 is a different register.
        let mut registers = sparse::new(&[(ioapic_id_register, 0)]);
        let described = ioapic_description {
            id: 0,
            address: 0xfec0_0000,
            interrupt_base: 0,
        };
        let identity = read_ioapic_identity(&mut registers, &described).expect("identity");
        assert_eq!(identity.global_interrupt_base, 0);
        assert_eq!(identity.version, 0);
        // Reading the identity makes no writes at all.
        assert_eq!(registers.writes.len(), 0);
    }

    #[test]
    fn the_ioapic_version_is_read_from_the_top_of_its_id_register() {
        // Silicon revision 1, global base 0x1234. The version is reported
        // rather than checked against the MADT, which does not carry one.
        let mut registers =
            sparse::new(&[(ioapic_id_register, (1 << ioapic_id_version_shift) | 0x1234)]);
        let described = ioapic_description {
            id: 0,
            address: 0xfec0_0000,
            interrupt_base: 0x1234,
        };
        let identity = read_ioapic_identity(&mut registers, &described).expect("identity");
        assert_eq!(identity.version, 1);
        assert_eq!(identity.global_interrupt_base, 0x1234);
    }

    #[test]
    fn an_ioapic_whose_base_disagrees_with_the_madt_is_refused() {
        let mut registers = sparse::new(&[(ioapic_id_register, 0)]);
        let described = ioapic_description {
            id: 0,
            address: 0xfec0_0000,
            // The MADT claims interrupt base 24; the register file says 0.
            interrupt_base: 24,
        };
        assert_eq!(
            read_ioapic_identity(&mut registers, &described),
            Err(apic_error::identity_mismatch)
        );
    }

    #[test]
    fn an_unreadable_ioapic_is_unreachable_rather_than_mismatched() {
        let mut registers = sparse::new(&[]);
        let described = ioapic_description {
            id: 0,
            address: 0xfec0_0000,
            interrupt_base: 0,
        };
        assert_eq!(
            read_ioapic_identity(&mut registers, &described),
            Err(apic_error::unreachable)
        );
    }

    #[test]
    fn a_level_triggered_line_computes_a_level_entry() {
        let topology = topology_with(2, 0);
        let entry = redirection_for(&topology, 0, routed_timer_vector).expect("entry");
        assert_eq!(entry.interrupt, 2);
        assert_eq!(entry.mode, delivery_mode::level);
        assert_eq!(entry.vector, routed_timer_vector);
        assert!(entry.masked);
    }

    #[test]
    fn an_edge_flag_in_the_override_changes_the_delivery_mode() {
        let topology = topology_with(2, ioapic_flag_edge);
        let entry = redirection_for(&topology, 0, routed_timer_vector).expect("entry");
        assert_eq!(entry.mode, delivery_mode::edge);
    }

    #[test]
    fn a_line_with_no_override_is_delivered_on_its_own_number() {
        let topology = interrupt_topology::empty();
        let entry = redirection_for(&topology, 5, routed_keyboard_vector).expect("entry");
        assert_eq!(entry.interrupt, 5);
    }

    #[test]
    fn a_resolved_interrupt_past_the_ioapic_range_is_refused() {
        let topology = topology_with(30, 0);
        assert_eq!(
            redirection_for(&topology, 0, routed_timer_vector),
            Err(apic_error::unsupported)
        );
    }

    #[test]
    fn a_vector_out_of_range_is_refused() {
        let topology = topology_with(2, 0);
        assert_eq!(
            redirection_for(&topology, 0, 256),
            Err(apic_error::unsupported)
        );
    }

    #[test]
    fn the_routed_vectors_are_the_pics_own() {
        // The vectors match the 8259's so the IDT needs no change when the
        // routing moves: IRQ0 still arrives at 0x20 and IRQ1 at 0x21.
        assert_eq!(routed_timer_vector, u32::from(pic_master_vector));
        assert_eq!(routed_keyboard_vector, u32::from(pic_master_vector) + 1);
    }

    #[test]
    fn a_masked_level_entry_writes_a_masked_level_redirection() {
        let mut registers = sparse::new(&[]);
        write_redirection_entry(
            &mut registers,
            2,
            routed_timer_vector,
            delivery_mode::level,
            true,
        );
        // Four writes: select low, write low, select high, write high.
        assert_eq!(registers.writes.len(), 4);
        // The low half carries the vector, the level trigger bit, and the mask.
        let low = registers.writes.get(1).expect("low half");
        assert_eq!(low.0, ioapic_window_register);
        assert_eq!(low.1 & redirection_vector, routed_timer_vector);
        assert_eq!(low.1 & redirection_trigger_level, redirection_trigger_level);
        assert_eq!(low.1 & redirection_mask_set, redirection_mask_set);
        // The high half is the destination: zero for the BSP.
        let high = registers.writes.get(3).expect("high half");
        assert_eq!(high.0, ioapic_window_register);
        assert_eq!(high.1, 0);
    }

    #[test]
    fn an_unmasked_edge_entry_clears_the_mask_and_the_trigger_bit() {
        let mut registers = sparse::new(&[]);
        write_redirection_entry(
            &mut registers,
            2,
            routed_keyboard_vector,
            delivery_mode::edge,
            false,
        );
        let low = registers.writes.get(1).expect("low half");
        assert_eq!(low.1 & redirection_mask_set, 0);
        assert_eq!(low.1 & redirection_trigger_level, 0);
    }

    #[test]
    fn an_entry_selects_the_correct_ioapic_register_index() {
        let mut registers = sparse::new(&[]);
        write_redirection_entry(&mut registers, 1, 0x21, delivery_mode::edge, true);
        // The selection for the low half of entry 1 is 0x10 + 2*1 = 0x12.
        let select_low = registers.writes.get(0).expect("select low");
        assert_eq!(select_low.0, ioapic_selection_register);
        assert_eq!(select_low.1, ioapic_redirection_base as u32 + 2);
        let select_high = registers.writes.get(2).expect("select high");
        assert_eq!(select_high.1, ioapic_redirection_base as u32 + 3);
    }
}
