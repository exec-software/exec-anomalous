//! Bounded ACPI table discovery, per
//! [ADR 0391](../../../../docs/adr/0391-discover-platform-topology-from-acpi.md).
//!
//! Firmware tables are untrusted input. Every length, count and offset here
//! comes from the tables themselves, so each one is checked against the
//! readable window and against its own enclosing structure before it is used.
//! A table that does not fit, does not checksum, or describes more than it
//! contains is rejected rather than read past.
//!
//! This reports the platform's interrupt and configuration topology. It
//! programs nothing. The local APIC, the IOAPIC and memory-mapped
//! configuration access are separate boundaries with their own records.
#![allow(dead_code)]

/// Threshold's bootstrap page tables identity-map addresses strictly below
/// 4 GiB, as `boot/threshold/x86_64/stage_2.S` records. Discovery runs on
/// those tables, so nothing above this is readable and a table that claims to
/// live there is rejected rather than mapped.
pub(super) const readable_limit: u64 = 1 << 32;

/// The BIOS data area holds the EBDA segment here.
const ebda_segment_pointer: u64 = 0x40e;
/// The EBDA is searched for one kilobyte from its own base.
const ebda_search_length: u64 = 1024;
const bios_search_start: u64 = 0xe_0000;
const bios_search_end: u64 = 0x10_0000;
/// The anchor is aligned to a sixteen-byte boundary in both windows.
const anchor_stride: u64 = 16;

const rsdp_signature: [u8; 8] = *b"RSD PTR ";
/// Bytes covered by the revision-one checksum.
const rsdp_legacy_length: usize = 20;
/// The whole structure from revision two onward.
const rsdp_extended_length: usize = 36;

pub(super) const sdt_header_length: u32 = 36;
/// A description table longer than this is refused outright, so the checksum
/// walk and every entry scan stay bounded whatever the firmware claims.
pub(super) const max_table_length: u32 = 64 * 1024;

/// Bounds on what one pass records. A platform with more is reported as
/// truncated rather than silently clipped.
pub(super) const max_ioapics: usize = 8;
pub(super) const max_overrides: usize = 24;
pub(super) const max_allocations: usize = 8;

const madt_entry_local_apic: u8 = 0;
const madt_entry_ioapic: u8 = 1;
const madt_entry_interrupt_override: u8 = 2;
const madt_entry_local_apic_address_override: u8 = 5;
const madt_entry_local_x2apic: u8 = 9;

/// The smallest entry that can carry a type and a length.
const madt_entry_minimum: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum acpi_error {
    /// No anchor with a valid signature and checksum was found.
    anchor_absent,
    /// A structure or table lies outside the readable window.
    unreadable,
    /// A signature matched but its checksum did not.
    checksum,
    /// A length or count is impossible for the structure that declares it.
    malformed,
}

/// Where the root table lives, and which of the two roots was used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct acpi_anchor {
    pub revision: u8,
    pub root: u64,
    /// True when the root is an XSDT with 64-bit entries.
    pub extended: bool,
    pub oem: [u8; 6],
}

impl acpi_anchor {
    pub fn entry_width(&self) -> u32 {
        if self.extended { 8 } else { 4 }
    }
}

/// One description table's identity, without its body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct acpi_table {
    pub signature: [u8; 4],
    pub address: u64,
    pub length: u32,
    pub revision: u8,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct ioapic {
    pub id: u8,
    pub address: u32,
    pub interrupt_base: u32,
}

/// A legacy ISA interrupt that the firmware has rerouted.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct interrupt_override {
    pub source: u8,
    pub interrupt: u32,
    pub flags: u16,
}

/// One memory-mapped configuration region, from MCFG.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct configuration_allocation {
    pub base: u64,
    pub segment: u16,
    pub start_bus: u8,
    pub end_bus: u8,
}

impl configuration_allocation {
    /// Bytes the region spans: one megabyte per bus. Saturating, because this
    /// is reachable on a value the parser's bus-order check did not build.
    pub fn length(&self) -> u64 {
        (u64::from(self.end_bus.saturating_sub(self.start_bus)) + 1) << 20
    }
}

/// Firmware describes the timer block. Only its MMIO capabilities register
/// supplies the counter period (IA-PC HPET 1.0a §§2.3.4 and 3.2.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct hpet_info {
    pub block_id: u32,
    pub base: u64,
    pub number: u8,
    /// Minimum periodic interval in counter ticks, independent of frequency.
    pub minimum_tick: u16,
    /// Low nibble only. The upper nibble is reserved for OEM attributes.
    pub page_protection: u8,
}

/// What the MADT says about interrupt delivery.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct interrupt_topology {
    pub local_apic_address: u64,
    /// Set when the firmware reports an 8259 pair to be masked.
    pub legacy_pic_present: bool,
    pub ioapics: [ioapic; max_ioapics],
    pub ioapic_count: u8,
    pub overrides: [interrupt_override; max_overrides],
    pub override_count: u8,
    /// Enabled processor-local APIC entries, saturating at `u16::MAX`.
    pub local_apics: u16,
    /// True when an entry did not fit a bound above, so the list is partial.
    pub truncated: bool,
}

impl interrupt_topology {
    /// An empty topology: no local APIC, no IOAPICs, no overrides. Every
    /// lookup on it answers with the firmware-absent default.
    pub(super) fn empty() -> Self {
        Self {
            local_apic_address: 0,
            legacy_pic_present: false,
            ioapics: [ioapic::default(); max_ioapics],
            ioapic_count: 0,
            overrides: [interrupt_override::default(); max_overrides],
            override_count: 0,
            local_apics: 0,
            truncated: false,
        }
    }

    /// The interrupt this legacy ISA line is delivered on.
    pub fn resolve(&self, source: u8) -> u32 {
        self.overrides[..usize::from(self.override_count)]
            .iter()
            .find(|entry| entry.source == source)
            .map_or(u32::from(source), |entry| entry.interrupt)
    }

    /// The override's flag word for this legacy ISA line, or zero when the
    /// firmware describes no override and the line keeps its default. The flag
    /// word is what ADR 0392 reads to tell an edge-triggered line from a
    /// level-triggered one, so it is looked up by source rather than folded
    /// into `resolve`, which answers a different question.
    pub fn flags_for(&self, source: u8) -> u16 {
        self.overrides[..usize::from(self.override_count)]
            .iter()
            .find(|entry| entry.source == source)
            .map_or(0, |entry| entry.flags)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct configuration_space {
    pub allocations: [configuration_allocation; max_allocations],
    pub count: u8,
    pub truncated: bool,
}

/// Read `buffer.len()` bytes of physical memory, or refuse.
///
/// The accessor refuses anything outside the readable window; the parser
/// checks the same bound before asking, so neither side relies on the other.
type reader<'a> = &'a mut dyn FnMut(u64, &mut [u8]) -> bool;

pub(super) fn readable(address: u64, length: u64) -> bool {
    match address.checked_add(length) {
        Some(end) => end <= readable_limit,
        None => false,
    }
}

fn fetch(read: reader, address: u64, buffer: &mut [u8]) -> Result<(), acpi_error> {
    if !readable(address, buffer.len() as u64) {
        return Err(acpi_error::unreadable);
    }
    if read(address, buffer) {
        Ok(())
    } else {
        Err(acpi_error::unreadable)
    }
}

fn word(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn dword(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn quad(bytes: &[u8], offset: usize) -> u64 {
    u64::from(dword(bytes, offset)) | (u64::from(dword(bytes, offset + 4)) << 32)
}

/// Sum a span in bounded chunks. A valid structure sums to zero modulo 256.
fn sums_to_zero(read: reader, address: u64, length: u32) -> Result<bool, acpi_error> {
    if length == 0 || length > max_table_length {
        return Err(acpi_error::malformed);
    }
    if !readable(address, u64::from(length)) {
        return Err(acpi_error::unreadable);
    }
    let mut total: u8 = 0;
    let mut taken = 0u32;
    let mut chunk = [0u8; 64];
    while taken < length {
        let want = core::cmp::min(chunk.len() as u32, length - taken) as usize;
        fetch(read, address + u64::from(taken), &mut chunk[..want])?;
        for byte in &chunk[..want] {
            total = total.wrapping_add(*byte);
        }
        taken += want as u32;
    }
    Ok(total == 0)
}

/// Validate one candidate anchor. A matched signature with a bad checksum is
/// reported as such rather than skipped, so a corrupted anchor is visible.
fn read_anchor(read: reader, address: u64) -> Result<Option<acpi_anchor>, acpi_error> {
    let mut head = [0u8; rsdp_legacy_length];
    if fetch(read, address, &mut head).is_err() {
        return Ok(None);
    }
    if head[..8] != rsdp_signature {
        return Ok(None);
    }
    if !sums_to_zero(read, address, rsdp_legacy_length as u32)? {
        return Err(acpi_error::checksum);
    }
    let revision = head[15];
    let mut oem = [0u8; 6];
    oem.copy_from_slice(&head[9..15]);
    let rsdt = u64::from(dword(&head, 16));

    if revision < 2 {
        if rsdt == 0 {
            return Err(acpi_error::malformed);
        }
        return Ok(Some(acpi_anchor {
            revision,
            root: rsdt,
            extended: false,
            oem,
        }));
    }

    let mut full = [0u8; rsdp_extended_length];
    fetch(read, address, &mut full)?;
    let length = dword(&full, 20);
    // The declared length must cover the structure the revision defines and
    // must not reach past it into memory this parser never validated.
    if (length as usize) < rsdp_extended_length || length > max_table_length {
        return Err(acpi_error::malformed);
    }
    if !sums_to_zero(read, address, length)? {
        return Err(acpi_error::checksum);
    }
    let xsdt = quad(&full, 24);
    // Fall back to the 32-bit root when the extended one is absent or beyond
    // the window. A revision-two anchor with neither root is malformed.
    let (root, extended) = if xsdt != 0 && readable(xsdt, u64::from(sdt_header_length)) {
        (xsdt, true)
    } else if rsdt != 0 {
        (rsdt, false)
    } else {
        return Err(acpi_error::malformed);
    };
    Ok(Some(acpi_anchor {
        revision,
        root,
        extended,
        oem,
    }))
}

/// Search the EBDA and the upper BIOS window for the anchor.
pub(super) fn find_anchor(read: reader) -> Result<acpi_anchor, acpi_error> {
    let mut pointer = [0u8; 2];
    let ebda = if fetch(read, ebda_segment_pointer, &mut pointer).is_ok() {
        u64::from(word(&pointer, 0)) << 4
    } else {
        0
    };
    // A segment below the BIOS data area is firmware nonsense, not an EBDA.
    if ebda >= 0x400 {
        let mut address = ebda;
        while address < ebda + ebda_search_length {
            if let Some(found) = read_anchor(read, address)? {
                return Ok(found);
            }
            address += anchor_stride;
        }
    }
    let mut address = bios_search_start;
    while address < bios_search_end {
        if let Some(found) = read_anchor(read, address)? {
            return Ok(found);
        }
        address += anchor_stride;
    }
    Err(acpi_error::anchor_absent)
}

/// Read and validate one description table's header.
pub(super) fn read_table(read: reader, address: u64) -> Result<acpi_table, acpi_error> {
    let mut head = [0u8; sdt_header_length as usize];
    fetch(read, address, &mut head)?;
    let length = dword(&head, 4);
    if !(sdt_header_length..=max_table_length).contains(&length) {
        return Err(acpi_error::malformed);
    }
    if !sums_to_zero(read, address, length)? {
        return Err(acpi_error::checksum);
    }
    let mut signature = [0u8; 4];
    signature.copy_from_slice(&head[..4]);
    Ok(acpi_table {
        signature,
        address,
        length,
        revision: head[8],
    })
}

/// Hand every valid table in the root to `visit`, and count what was rejected.
///
/// A rejected table does not stop the walk: one unreadable or miscomputed
/// table must not hide the rest of the platform's description.
pub(super) fn tables(
    read: reader,
    anchor: &acpi_anchor,
    mut visit: impl FnMut(&acpi_table),
) -> Result<u16, acpi_error> {
    let root = read_table(read, anchor.root)?;
    // The anchor says which root this is; the table must agree. Without this
    // a mismatched anchor points the walk at any checksummed table, whose
    // body would then be read as a list of addresses.
    let expected: &[u8; 4] = if anchor.extended { b"XSDT" } else { b"RSDT" };
    if root.signature != *expected {
        return Err(acpi_error::malformed);
    }
    let width = anchor.entry_width();
    let body = root.length - sdt_header_length;
    if !body.is_multiple_of(width) {
        return Err(acpi_error::malformed);
    }
    let count = body / width;
    let mut rejected = 0u16;
    for index in 0..count {
        let at = anchor.root + u64::from(sdt_header_length) + u64::from(index * width);
        let mut entry = [0u8; 8];
        let slot = &mut entry[..width as usize];
        if fetch(read, at, slot).is_err() {
            rejected = rejected.saturating_add(1);
            continue;
        }
        let address = if anchor.extended {
            quad(&entry, 0)
        } else {
            u64::from(dword(&entry, 0))
        };
        if address == 0 {
            rejected = rejected.saturating_add(1);
            continue;
        }
        match read_table(read, address) {
            Ok(table) => visit(&table),
            Err(_) => rejected = rejected.saturating_add(1),
        }
    }
    Ok(rejected)
}

/// Walk one table's variable-length entry list.
///
/// Each entry must declare a length of at least two that does not reach past
/// the table, so a zero length cannot stall the walk and an overlong one
/// cannot read beyond what the checksum covered.
fn entries(
    read: reader,
    table: &acpi_table,
    start: u32,
    mut visit: impl FnMut(u8, &[u8]) -> bool,
) -> Result<(), acpi_error> {
    if start > table.length {
        return Err(acpi_error::malformed);
    }
    let mut offset = start;
    while offset + u32::from(madt_entry_minimum) <= table.length {
        let mut head = [0u8; 2];
        fetch(read, table.address + u64::from(offset), &mut head)?;
        let kind = head[0];
        let length = head[1];
        if length < madt_entry_minimum {
            return Err(acpi_error::malformed);
        }
        if offset + u32::from(length) > table.length {
            return Err(acpi_error::malformed);
        }
        let mut body = [0u8; 256];
        let span = &mut body[..usize::from(length)];
        fetch(read, table.address + u64::from(offset), span)?;
        if !visit(kind, span) {
            return Ok(());
        }
        offset += u32::from(length);
    }
    Ok(())
}

/// Summarize the MADT: the local APIC base, the IOAPICs, and the overrides.
pub(super) fn interrupt_topology(
    read: reader,
    table: &acpi_table,
) -> Result<interrupt_topology, acpi_error> {
    if table.signature != *b"APIC" {
        return Err(acpi_error::malformed);
    }
    if table.length < sdt_header_length + 8 {
        return Err(acpi_error::malformed);
    }
    let mut fixed = [0u8; 8];
    fetch(
        read,
        table.address + u64::from(sdt_header_length),
        &mut fixed,
    )?;
    let mut found = interrupt_topology::empty();
    found.local_apic_address = u64::from(dword(&fixed, 0));
    found.legacy_pic_present = dword(&fixed, 4) & 1 != 0;

    let mut truncated = false;
    let mut local_apics = 0u16;
    let mut ioapic_count = 0usize;
    let mut override_count = 0usize;
    let mut address_override = None;
    let mut invalid = false;

    entries(read, table, sdt_header_length + 8, |kind, body| {
        match kind {
            madt_entry_interrupt_override if body.len() < 10 || body[2] != 0 || body[3] >= 16 => {
                invalid = true;
                return false;
            }
            madt_entry_ioapic if body.len() < 12 => {
                invalid = true;
                return false;
            }
            madt_entry_local_apic_address_override
                if body.len() < 12 || address_override.is_some() =>
            {
                invalid = true;
                return false;
            }
            madt_entry_local_apic if body.len() >= 8 => {
                // Bit zero is enabled; bit one is online-capable. Count only
                // what the firmware says is usable now.
                if dword(body, 4) & 1 != 0 {
                    local_apics = local_apics.saturating_add(1);
                }
            }
            madt_entry_local_x2apic if body.len() >= 16 => {
                if dword(body, 8) & 1 != 0 {
                    local_apics = local_apics.saturating_add(1);
                }
            }
            madt_entry_ioapic if body.len() >= 12 => {
                if ioapic_count < max_ioapics {
                    found.ioapics[ioapic_count] = ioapic {
                        id: body[2],
                        address: dword(body, 4),
                        interrupt_base: dword(body, 8),
                    };
                    ioapic_count += 1;
                } else {
                    truncated = true;
                }
            }
            madt_entry_interrupt_override if body.len() >= 10 => {
                if override_count < max_overrides {
                    found.overrides[override_count] = interrupt_override {
                        source: body[3],
                        interrupt: dword(body, 4),
                        flags: word(body, 8),
                    };
                    override_count += 1;
                } else {
                    truncated = true;
                }
            }
            madt_entry_local_apic_address_override if body.len() >= 12 => {
                address_override = Some(quad(body, 4));
            }
            // An entry this record does not interpret is skipped by length,
            // which is why the length checks above are the load-bearing part.
            _ => {}
        }
        true
    })?;

    if invalid {
        return Err(acpi_error::malformed);
    }
    if let Some(address) = address_override {
        found.local_apic_address = address;
    }
    found.ioapic_count = ioapic_count as u8;
    found.override_count = override_count as u8;
    found.local_apics = local_apics;
    found.truncated = truncated;
    Ok(found)
}

/// Summarize MCFG: the memory-mapped configuration regions.
pub(super) fn configuration_space(
    read: reader,
    table: &acpi_table,
) -> Result<configuration_space, acpi_error> {
    if table.signature != *b"MCFG" {
        return Err(acpi_error::malformed);
    }
    const reserved: u32 = 8;
    const allocation_length: u32 = 16;
    let first = sdt_header_length + reserved;
    if table.length < first {
        return Err(acpi_error::malformed);
    }
    let body = table.length - first;
    if !body.is_multiple_of(allocation_length) {
        return Err(acpi_error::malformed);
    }
    let mut found = configuration_space {
        allocations: [configuration_allocation::default(); max_allocations],
        count: 0,
        truncated: false,
    };
    let mut count = 0usize;
    for index in 0..(body / allocation_length) {
        let at = table.address + u64::from(first + index * allocation_length);
        let mut entry = [0u8; allocation_length as usize];
        fetch(read, at, &mut entry)?;
        let start_bus = entry[10];
        let end_bus = entry[11];
        if end_bus < start_bus {
            return Err(acpi_error::malformed);
        }
        if count == max_allocations {
            found.truncated = true;
            break;
        }
        found.allocations[count] = configuration_allocation {
            base: quad(&entry, 0),
            segment: word(&entry, 8),
            start_bus,
            end_bus,
        };
        count += 1;
    }
    found.count = count as u8;
    Ok(found)
}

/// Decode a checksummed revision-one HPET table from the root walk.
/// The entire table is 56 bytes, including the 36-byte SDT header. Bytes
/// 44..52 are one GAS address. Discovery alone authorizes no access to it.
pub(super) fn hpet(read: reader, table: &acpi_table) -> Result<hpet_info, acpi_error> {
    const body_length: usize = 20;
    if table.signature != *b"HPET"
        || table.revision != 1
        || table.length != sdt_header_length + body_length as u32
    {
        return Err(acpi_error::malformed);
    }
    let body_address = table
        .address
        .checked_add(u64::from(sdt_header_length))
        .ok_or(acpi_error::unreadable)?;
    let mut body = [0u8; body_length];
    fetch(read, body_address, &mut body)?;
    // Accept a system-memory register block with no bit offset. QEMU
    // leaves the GAS width unspecified. HPET 1.0a reserves the fourth byte.
    let base = quad(&body, 8);
    let page_protection = body[19] & 0xf;
    if body[4] != 0
        || !matches!(body[5], 0 | 32 | 64)
        || body[6] != 0
        || body[7] != 0
        || base == 0
        || !base.is_multiple_of(1024)
        || page_protection > 2
    {
        return Err(acpi_error::malformed);
    }
    Ok(hpet_info {
        block_id: dword(&body, 0),
        base,
        number: body[16],
        minimum_tick: word(&body, 17),
        page_protection,
    })
}

#[cfg(not(test))]
pub(super) fn physical_reader() -> impl FnMut(u64, &mut [u8]) -> bool {
    use core::ptr;
    |address, buffer| {
        if !readable(address, buffer.len() as u64) {
            return false;
        }
        // SAFETY: Threshold's bootstrap page tables identity-map every address
        // strictly below `readable_limit`, which the check above enforces, and
        // discovery runs on those tables on the single boot processor before
        // any other mapping is installed. Firmware memory is read only, a byte
        // at a time through a volatile read so nothing is reordered or widened
        // across a region the firmware may map to a device.
        for (index, slot) in buffer.iter_mut().enumerate() {
            *slot = unsafe { ptr::read_volatile((address as *const u8).add(index)) };
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const region_bytes: usize = 256;
    const region_slots: usize = 12;

    /// A sparse stand-in for physical memory. A read that touches a byte no
    /// region holds is refused, exactly as the real accessor refuses anything
    /// outside the identity-mapped window.
    struct space {
        bases: [u64; region_slots],
        lengths: [usize; region_slots],
        data: [[u8; region_bytes]; region_slots],
        used: usize,
    }

    impl space {
        fn new() -> Self {
            Self {
                bases: [0; region_slots],
                lengths: [0; region_slots],
                data: [[0; region_bytes]; region_slots],
                used: 0,
            }
        }

        fn place(&mut self, base: u64, bytes: &[u8]) -> &mut Self {
            assert!(self.used < region_slots, "too many regions");
            assert!(bytes.len() <= region_bytes, "region too long");
            let slot = self.used;
            self.bases[slot] = base;
            self.lengths[slot] = bytes.len();
            self.data[slot][..bytes.len()].copy_from_slice(bytes);
            self.used += 1;
            self
        }

        fn byte(&self, address: u64) -> Option<u8> {
            for slot in 0..self.used {
                let base = self.bases[slot];
                if address >= base && address < base + self.lengths[slot] as u64 {
                    return Some(self.data[slot][(address - base) as usize]);
                }
            }
            None
        }

        fn reader(&self) -> impl FnMut(u64, &mut [u8]) -> bool + '_ {
            move |address, buffer| {
                for (index, slot) in buffer.iter_mut().enumerate() {
                    match self.byte(address + index as u64) {
                        Some(value) => *slot = value,
                        None => return false,
                    }
                }
                true
            }
        }
    }

    /// Set the byte at `index` so `span` sums to zero modulo 256.
    fn seal(bytes: &mut [u8], index: usize, span: core::ops::Range<usize>) {
        bytes[index] = 0;
        let total = bytes[span].iter().fold(0u8, |sum, b| sum.wrapping_add(*b));
        bytes[index] = total.wrapping_neg();
    }

    fn anchor_v1(rsdt: u32) -> [u8; rsdp_legacy_length] {
        let mut bytes = [0u8; rsdp_legacy_length];
        bytes[..8].copy_from_slice(&rsdp_signature);
        bytes[9..15].copy_from_slice(b"EXECSW");
        bytes[15] = 1;
        bytes[16..20].copy_from_slice(&rsdt.to_le_bytes());
        seal(&mut bytes, 8, 0..rsdp_legacy_length);
        bytes
    }

    fn anchor_v2(rsdt: u32, xsdt: u64) -> [u8; rsdp_extended_length] {
        let mut bytes = [0u8; rsdp_extended_length];
        bytes[..8].copy_from_slice(&rsdp_signature);
        bytes[9..15].copy_from_slice(b"EXECSW");
        bytes[15] = 2;
        bytes[16..20].copy_from_slice(&rsdt.to_le_bytes());
        bytes[20..24].copy_from_slice(&(rsdp_extended_length as u32).to_le_bytes());
        bytes[24..32].copy_from_slice(&xsdt.to_le_bytes());
        seal(&mut bytes, 8, 0..rsdp_legacy_length);
        seal(&mut bytes, 32, 0..rsdp_extended_length);
        bytes
    }

    /// Build a description table with `body` after the 36-byte header.
    fn table(signature: &[u8; 4], body: &[u8]) -> [u8; region_bytes] {
        let mut bytes = [0u8; region_bytes];
        let length = sdt_header_length as usize + body.len();
        bytes[..4].copy_from_slice(signature);
        bytes[4..8].copy_from_slice(&(length as u32).to_le_bytes());
        bytes[8] = 1;
        bytes[10..16].copy_from_slice(b"EXECSW");
        bytes[sdt_header_length as usize..length].copy_from_slice(body);
        seal(&mut bytes, 9, 0..length);
        bytes
    }

    fn truncate(bytes: &[u8; region_bytes]) -> &[u8] {
        let length = dword(bytes, 4) as usize;
        &bytes[..length]
    }

    /// A root table whose entries are 32-bit addresses.
    fn rsdt(addresses: &[u32]) -> [u8; region_bytes] {
        let mut body = [0u8; region_bytes];
        for (index, address) in addresses.iter().enumerate() {
            body[index * 4..index * 4 + 4].copy_from_slice(&address.to_le_bytes());
        }
        table(b"RSDT", &body[..addresses.len() * 4])
    }

    fn xsdt(addresses: &[u64]) -> [u8; region_bytes] {
        let mut body = [0u8; region_bytes];
        for (index, address) in addresses.iter().enumerate() {
            body[index * 8..index * 8 + 8].copy_from_slice(&address.to_le_bytes());
        }
        table(b"XSDT", &body[..addresses.len() * 8])
    }

    fn madt(local_apic: u32, flags: u32, entries: &[&[u8]]) -> [u8; region_bytes] {
        let mut body = [0u8; region_bytes];
        body[..4].copy_from_slice(&local_apic.to_le_bytes());
        body[4..8].copy_from_slice(&flags.to_le_bytes());
        let mut at = 8;
        for entry in entries {
            body[at..at + entry.len()].copy_from_slice(entry);
            at += entry.len();
        }
        table(b"APIC", &body[..at])
    }

    fn ioapic_entry(id: u8, address: u32, base: u32) -> [u8; 12] {
        let mut entry = [0u8; 12];
        entry[0] = madt_entry_ioapic;
        entry[1] = 12;
        entry[2] = id;
        entry[4..8].copy_from_slice(&address.to_le_bytes());
        entry[8..12].copy_from_slice(&base.to_le_bytes());
        entry
    }

    fn override_entry(source: u8, interrupt: u32, flags: u16) -> [u8; 10] {
        let mut entry = [0u8; 10];
        entry[0] = madt_entry_interrupt_override;
        entry[1] = 10;
        entry[3] = source;
        entry[4..8].copy_from_slice(&interrupt.to_le_bytes());
        entry[8..10].copy_from_slice(&flags.to_le_bytes());
        entry
    }

    fn local_apic_entry(id: u8, enabled: bool) -> [u8; 8] {
        let mut entry = [0u8; 8];
        entry[1] = 8;
        entry[2] = id;
        entry[3] = id;
        entry[4..8].copy_from_slice(&u32::from(enabled).to_le_bytes());
        entry
    }

    fn ebda_at(segment: u16) -> [u8; 2] {
        segment.to_le_bytes()
    }

    #[test]
    fn an_anchor_is_found_through_the_ebda_segment_pointer() {
        let mut built = space::new();
        built.place(ebda_segment_pointer, &ebda_at(0x9fc0));
        built.place(0x9fc0 << 4, &anchor_v1(0x2_0000));
        let found = find_anchor(&mut built.reader()).expect("no anchor");
        assert_eq!(found.revision, 1);
        assert_eq!(found.root, 0x2_0000);
        assert!(!found.extended);
        assert_eq!(&found.oem, b"EXECSW");
        assert_eq!(found.entry_width(), 4);
    }

    #[test]
    fn an_anchor_is_found_in_the_upper_bios_window_with_no_ebda() {
        let mut built = space::new();
        built.place(0xe_f000, &anchor_v1(0x2_0000));
        let found = find_anchor(&mut built.reader()).expect("no anchor");
        assert_eq!(found.root, 0x2_0000);
    }

    #[test]
    fn an_implausible_ebda_segment_is_ignored_and_the_window_still_searched() {
        let mut built = space::new();
        // A segment below the BIOS data area cannot be an EBDA.
        built.place(ebda_segment_pointer, &ebda_at(0x0010));
        built.place(0xe_f000, &anchor_v1(0x2_0000));
        let found = find_anchor(&mut built.reader()).expect("no anchor");
        assert_eq!(found.root, 0x2_0000);
    }

    #[test]
    fn an_absent_anchor_is_reported_without_reading_outside_the_window() {
        let built = space::new();
        assert_eq!(
            find_anchor(&mut built.reader()),
            Err(acpi_error::anchor_absent)
        );
    }

    #[test]
    fn a_matched_signature_with_a_bad_checksum_is_reported_not_skipped() {
        let mut bytes = anchor_v1(0x2_0000);
        bytes[8] = bytes[8].wrapping_add(1);
        let mut built = space::new();
        built.place(0xe_f000, &bytes);
        assert_eq!(find_anchor(&mut built.reader()), Err(acpi_error::checksum));
    }

    #[test]
    fn a_revision_two_anchor_prefers_the_extended_root() {
        let mut built = space::new();
        built.place(0xe_f000, &anchor_v2(0x2_0000, 0x3_0000));
        built.place(0x3_0000, truncate(&xsdt(&[])));
        let found = find_anchor(&mut built.reader()).expect("no anchor");
        assert_eq!(found.revision, 2);
        assert_eq!(found.root, 0x3_0000);
        assert!(found.extended);
        assert_eq!(found.entry_width(), 8);
    }

    #[test]
    fn a_revision_two_anchor_falls_back_when_the_extended_root_is_unreachable() {
        let mut built = space::new();
        // An XSDT above the identity-mapped window cannot be read at all.
        built.place(0xe_f000, &anchor_v2(0x2_0000, readable_limit + 0x1000));
        let found = find_anchor(&mut built.reader()).expect("no anchor");
        assert_eq!(found.root, 0x2_0000);
        assert!(!found.extended);
    }

    #[test]
    fn a_revision_two_anchor_with_neither_root_is_malformed() {
        let mut built = space::new();
        built.place(0xe_f000, &anchor_v2(0, 0));
        assert_eq!(find_anchor(&mut built.reader()), Err(acpi_error::malformed));
    }

    #[test]
    fn a_revision_one_anchor_with_no_root_is_malformed() {
        let mut built = space::new();
        built.place(0xe_f000, &anchor_v1(0));
        assert_eq!(find_anchor(&mut built.reader()), Err(acpi_error::malformed));
    }

    #[test]
    fn a_table_is_rejected_for_a_bad_checksum_and_an_impossible_length() {
        let mut broken = table(b"FACP", &[0; 8]);
        broken[9] = broken[9].wrapping_add(1);
        let mut built = space::new();
        built.place(0x2_0000, truncate(&broken));
        assert_eq!(
            read_table(&mut built.reader(), 0x2_0000),
            Err(acpi_error::checksum)
        );

        let mut short = table(b"FACP", &[]);
        short[4..8].copy_from_slice(&(sdt_header_length - 1).to_le_bytes());
        let mut built = space::new();
        built.place(0x2_0000, &short);
        assert_eq!(
            read_table(&mut built.reader(), 0x2_0000),
            Err(acpi_error::malformed)
        );

        let mut huge = table(b"FACP", &[]);
        huge[4..8].copy_from_slice(&(max_table_length + 1).to_le_bytes());
        let mut built = space::new();
        built.place(0x2_0000, &huge);
        assert_eq!(
            read_table(&mut built.reader(), 0x2_0000),
            Err(acpi_error::malformed)
        );
    }

    #[test]
    fn the_root_walk_visits_valid_tables_and_counts_the_rest() {
        let good = table(b"FACP", &[0; 8]);
        let mut bad = table(b"SSDT", &[0; 8]);
        bad[9] = bad[9].wrapping_add(1);
        let mut built = space::new();
        built.place(0xe_f000, &anchor_v1(0x2_0000));
        // Four entries: one valid, one miscomputed, one absent, one unmapped.
        built.place(
            0x2_0000,
            truncate(&rsdt(&[0x3_0000, 0x4_0000, 0, 0x9_0000])),
        );
        built.place(0x3_0000, truncate(&good));
        built.place(0x4_0000, truncate(&bad));
        let mut reader = built.reader();
        let anchor = find_anchor(&mut reader).expect("no anchor");
        let mut seen = [[0u8; 4]; 4];
        let mut count = 0;
        let rejected = tables(&mut reader, &anchor, |found| {
            seen[count] = found.signature;
            count += 1;
        })
        .expect("walk failed");
        assert_eq!(count, 1);
        assert_eq!(&seen[0], b"FACP");
        assert_eq!(rejected, 3);
    }

    #[test]
    fn a_root_whose_signature_contradicts_the_anchor_is_malformed() {
        // A checksummed table that is not a root at all.
        let mut built = space::new();
        built.place(0x2_0000, truncate(&table(b"FACP", &[0u8; 8])));
        let anchor = acpi_anchor {
            revision: 1,
            root: 0x2_0000,
            extended: false,
            oem: *b"EXECSW",
        };
        assert_eq!(
            tables(&mut built.reader(), &anchor, |_| {}),
            Err(acpi_error::malformed)
        );

        // A real RSDT, but the anchor claims 64-bit entries.
        let mut built = space::new();
        built.place(0x2_0000, truncate(&rsdt(&[0x3_0000, 0x4_0000])));
        let extended = acpi_anchor {
            extended: true,
            ..anchor
        };
        assert_eq!(
            tables(&mut built.reader(), &extended, |_| {}),
            Err(acpi_error::malformed)
        );
    }

    #[test]
    fn a_root_whose_body_is_not_a_whole_number_of_entries_is_malformed() {
        let mut root = rsdt(&[0x3_0000]);
        // Claim one byte more than four entries' worth.
        root[4..8].copy_from_slice(&(sdt_header_length + 5).to_le_bytes());
        seal(&mut root, 9, 0..(sdt_header_length as usize + 5));
        let mut built = space::new();
        built.place(0x2_0000, truncate(&root));
        let anchor = acpi_anchor {
            revision: 1,
            root: 0x2_0000,
            extended: false,
            oem: *b"EXECSW",
        };
        assert_eq!(
            tables(&mut built.reader(), &anchor, |_| {}),
            Err(acpi_error::malformed)
        );
    }

    #[test]
    fn a_non_isa_override_or_incomplete_routing_record_is_not_an_isa_default() {
        let mut wrong_bus = override_entry(0, 2, 0);
        wrong_bus[2] = 1;
        for record in [
            wrong_bus.as_slice(),
            &override_entry(16, 2, 0),
            &[madt_entry_ioapic, 2],
            &[madt_entry_interrupt_override, 2],
        ] {
            let image = madt(0xfee0_0000, 1, &[record]);
            let mut built = space::new();
            built.place(0x5_0000, truncate(&image));
            let mut reader = built.reader();
            let found = read_table(&mut reader, 0x5_0000).unwrap();
            assert_eq!(
                interrupt_topology(&mut reader, &found),
                Err(acpi_error::malformed)
            );
        }
    }

    #[test]
    fn the_madt_reports_the_local_apic_the_ioapics_and_the_overrides() {
        let built_madt = madt(
            0xfee0_0000,
            1,
            &[
                &local_apic_entry(0, true),
                &local_apic_entry(1, true),
                &local_apic_entry(2, false),
                &ioapic_entry(0, 0xfec0_0000, 0),
                &ioapic_entry(1, 0xfec1_0000, 24),
                &override_entry(0, 2, 0),
                &override_entry(9, 9, 0x000d),
            ],
        );
        let mut built = space::new();
        built.place(0x5_0000, truncate(&built_madt));
        let mut reader = built.reader();
        let found = read_table(&mut reader, 0x5_0000).expect("bad table");
        let topology = interrupt_topology(&mut reader, &found).expect("bad madt");
        assert_eq!(topology.local_apic_address, 0xfee0_0000);
        assert!(topology.legacy_pic_present);
        assert_eq!(topology.local_apics, 2, "a disabled processor was counted");
        assert_eq!(topology.ioapic_count, 2);
        assert_eq!(
            topology.ioapics[1],
            ioapic {
                id: 1,
                address: 0xfec1_0000,
                interrupt_base: 24,
            }
        );
        assert_eq!(topology.override_count, 2);
        assert!(!topology.truncated);
        // The timer on IRQ0 is delivered on interrupt 2 on most firmware.
        assert_eq!(topology.resolve(0), 2);
        assert_eq!(topology.resolve(9), 9);
        // An unremapped line falls through to its own number.
        assert_eq!(topology.resolve(1), 1);
    }

    #[test]
    fn a_local_apic_address_override_replaces_the_thirty_two_bit_base() {
        let mut entry = [0u8; 12];
        entry[0] = madt_entry_local_apic_address_override;
        entry[1] = 12;
        entry[4..12].copy_from_slice(&0x1_fee0_0000u64.to_le_bytes());
        let built_madt = madt(0xfee0_0000, 0, &[&entry]);
        let mut built = space::new();
        built.place(0x5_0000, truncate(&built_madt));
        let mut reader = built.reader();
        let found = read_table(&mut reader, 0x5_0000).expect("bad table");
        let topology = interrupt_topology(&mut reader, &found).expect("bad madt");
        assert_eq!(topology.local_apic_address, 0x1_fee0_0000);
        assert!(!topology.legacy_pic_present);
    }

    #[test]
    fn a_zero_length_entry_is_malformed_rather_than_an_endless_walk() {
        let built_madt = madt(0xfee0_0000, 0, &[&[madt_entry_ioapic, 0, 0, 0]]);
        let mut built = space::new();
        built.place(0x5_0000, truncate(&built_madt));
        let mut reader = built.reader();
        let found = read_table(&mut reader, 0x5_0000).expect("bad table");
        assert_eq!(
            interrupt_topology(&mut reader, &found),
            Err(acpi_error::malformed)
        );
    }

    #[test]
    fn an_entry_reaching_past_the_table_is_malformed() {
        let built_madt = madt(0xfee0_0000, 0, &[&[madt_entry_ioapic, 64, 0, 0]]);
        let mut built = space::new();
        built.place(0x5_0000, truncate(&built_madt));
        let mut reader = built.reader();
        let found = read_table(&mut reader, 0x5_0000).expect("bad table");
        assert_eq!(
            interrupt_topology(&mut reader, &found),
            Err(acpi_error::malformed)
        );
    }

    #[test]
    fn an_unknown_entry_type_is_skipped_by_its_length() {
        let mut unknown = [0u8; 16];
        unknown[0] = 0x7f;
        unknown[1] = 16;
        let built_madt = madt(
            0xfee0_0000,
            0,
            &[&unknown, &ioapic_entry(3, 0xfec0_0000, 0)],
        );
        let mut built = space::new();
        built.place(0x5_0000, truncate(&built_madt));
        let mut reader = built.reader();
        let found = read_table(&mut reader, 0x5_0000).expect("bad table");
        let topology = interrupt_topology(&mut reader, &found).expect("bad madt");
        assert_eq!(topology.ioapic_count, 1);
        assert_eq!(topology.ioapics[0].id, 3);
    }

    #[test]
    fn more_ioapics_than_the_bound_are_reported_as_truncated() {
        let entries: [[u8; 12]; max_ioapics + 2] = core::array::from_fn(|index| {
            ioapic_entry(index as u8, 0xfec0_0000 + (index as u32) * 0x1000, 0)
        });
        let refs: [&[u8]; max_ioapics + 2] = core::array::from_fn(|index| &entries[index][..]);
        let built_madt = madt(0xfee0_0000, 0, &refs);
        let mut built = space::new();
        built.place(0x5_0000, truncate(&built_madt));
        let mut reader = built.reader();
        let found = read_table(&mut reader, 0x5_0000).expect("bad table");
        let topology = interrupt_topology(&mut reader, &found).expect("bad madt");
        assert_eq!(usize::from(topology.ioapic_count), max_ioapics);
        assert!(
            topology.truncated,
            "a clipped list was reported as complete"
        );
    }

    #[test]
    fn a_table_that_is_not_a_madt_is_refused() {
        let other = table(b"FACP", &[0; 8]);
        let mut built = space::new();
        built.place(0x5_0000, truncate(&other));
        let mut reader = built.reader();
        let found = read_table(&mut reader, 0x5_0000).expect("bad table");
        assert_eq!(
            interrupt_topology(&mut reader, &found),
            Err(acpi_error::malformed)
        );
        assert_eq!(
            configuration_space(&mut reader, &found),
            Err(acpi_error::malformed)
        );
    }

    fn hpet_body(base: u64) -> [u8; 20] {
        let mut body = [0; 20];
        body[..4].copy_from_slice(&0x8086_a201u32.to_le_bytes());
        body[8..16].copy_from_slice(&base.to_le_bytes());
        body
    }

    #[test]
    fn hpet_consumes_only_the_twenty_bytes_after_the_header() {
        let base = 0x1234_fed0_0000;
        let mut body = hpet_body(base);
        body[16..].copy_from_slice(&[1, 0x34, 0x12, 0xb2]);
        let bytes = table(b"HPET", &body);
        let address = readable_limit - 56;
        let mut memory = space::new();
        memory.place(address, truncate(&bytes));
        let descriptor = read_table(&mut memory.reader(), address).unwrap();
        let decoded = hpet(&mut memory.reader(), &descriptor).unwrap();
        assert_eq!(
            decoded,
            hpet_info {
                base,
                block_id: 0x8086_a201,
                number: 1,
                minimum_tick: 0x1234,
                page_protection: 2,
            }
        );
    }

    #[test]
    fn hpet_refuses_short_extended_or_unsupported_tables_before_reading() {
        let descriptor = acpi_table {
            signature: *b"HPET",
            address: u64::MAX,
            revision: 1,
            length: 56,
        };
        let mut no_read = |_: u64, _: &mut [u8]| panic!("invalid HPET read");
        for length in 0..56 {
            assert_eq!(
                hpet(
                    &mut no_read,
                    &acpi_table {
                        length,
                        ..descriptor
                    }
                ),
                Err(acpi_error::malformed)
            );
        }
        for invalid in [
            acpi_table {
                signature: *b"APIC",
                ..descriptor
            },
            acpi_table {
                revision: 2,
                ..descriptor
            },
            acpi_table {
                length: 57,
                ..descriptor
            },
        ] {
            assert_eq!(hpet(&mut no_read, &invalid), Err(acpi_error::malformed));
        }
        assert_eq!(hpet(&mut no_read, &descriptor), Err(acpi_error::unreadable));
    }

    #[test]
    fn hpet_accepts_q35_memory_and_declines_incompatible_address_descriptors() {
        let decode = |body: &[u8]| {
            let mut memory = space::new();
            memory.place(0x1000, truncate(&table(b"HPET", body)));
            let descriptor = read_table(&mut memory.reader(), 0x1000).unwrap();
            hpet(&mut memory.reader(), &descriptor)
        };
        let valid = hpet_body(0xfed0_0000);
        assert_eq!(decode(&valid).unwrap().base, 0xfed0_0000);
        for (index, value) in [(4, 1), (5, 8), (6, 1), (7, 1), (19, 3)] {
            let mut body = valid;
            body[index] = value;
            assert_eq!(decode(&body), Err(acpi_error::malformed));
        }
        for base in [0, 0xfed0_0004] {
            assert_eq!(decode(&hpet_body(base)), Err(acpi_error::malformed));
        }
    }

    #[test]
    fn mcfg_reports_each_allocation_and_the_bytes_it_spans() {
        let mut body = [0u8; 8 + 32];
        let first = 8;
        body[first..first + 8].copy_from_slice(&0xe000_0000u64.to_le_bytes());
        body[first + 10] = 0;
        body[first + 11] = 255;
        let second = first + 16;
        body[second..second + 8].copy_from_slice(&0xf000_0000u64.to_le_bytes());
        body[second + 8..second + 10].copy_from_slice(&1u16.to_le_bytes());
        body[second + 10] = 4;
        body[second + 11] = 7;
        let built_mcfg = table(b"MCFG", &body);
        let mut built = space::new();
        built.place(0x6_0000, truncate(&built_mcfg));
        let mut reader = built.reader();
        let found = read_table(&mut reader, 0x6_0000).expect("bad table");
        let space = configuration_space(&mut reader, &found).expect("bad mcfg");
        assert_eq!(space.count, 2);
        assert!(!space.truncated);
        assert_eq!(space.allocations[0].base, 0xe000_0000);
        assert_eq!(space.allocations[0].segment, 0);
        assert_eq!(space.allocations[0].length(), 256 << 20);
        assert_eq!(space.allocations[1].segment, 1);
        assert_eq!(space.allocations[1].length(), 4 << 20);
    }

    #[test]
    fn an_mcfg_with_a_partial_allocation_or_inverted_buses_is_malformed() {
        let built_mcfg = table(b"MCFG", &[0u8; 8 + 15]);
        let mut built = space::new();
        built.place(0x6_0000, truncate(&built_mcfg));
        let mut reader = built.reader();
        let found = read_table(&mut reader, 0x6_0000).expect("bad table");
        assert_eq!(
            configuration_space(&mut reader, &found),
            Err(acpi_error::malformed)
        );

        let mut body = [0u8; 8 + 16];
        body[8 + 10] = 8;
        body[8 + 11] = 4;
        let inverted = table(b"MCFG", &body);
        let mut built = space::new();
        built.place(0x6_0000, truncate(&inverted));
        let mut reader = built.reader();
        let found = read_table(&mut reader, 0x6_0000).expect("bad table");
        assert_eq!(
            configuration_space(&mut reader, &found),
            Err(acpi_error::malformed)
        );
    }

    #[test]
    fn nothing_at_or_above_the_readable_limit_is_touched() {
        assert!(readable(readable_limit - 1, 1));
        assert!(!readable(readable_limit - 1, 2));
        assert!(!readable(readable_limit, 1));
        assert!(!readable(u64::MAX, 1), "an address that wraps was allowed");
        let built = space::new();
        assert_eq!(
            read_table(&mut built.reader(), readable_limit - 8),
            Err(acpi_error::unreadable)
        );
    }
}
