//! Read-only PCIe configuration and interrupt resource descriptions (ADR 0402).
//! These values authorize neither a resize nor an interrupt-table write.

use super::{acpi, pci};

#[cfg(not(test))]
mod hardware;
#[cfg(not(test))]
pub(super) use hardware::report;
#[cfg(test)]
mod tests;

const q35_base: u64 = 0xb000_0000;
const rebar_id: u16 = 0x15;
const max_headers: usize = 64;
type result<T> = Result<T, &'static str>;
type reader<'a> = &'a dyn Fn(u32) -> Option<u32>;

/// The MCFG base describes bus zero. Do not subtract the start bus.
/// The conventional scan spans segment zero. ECAM admission is narrower.
fn page(space: &acpi::configuration_space, address: u32, host: u32, decode: u64) -> result<u64> {
    if space.truncated || space.count != 1 || address & !0xff00 != pci::selector {
        return Err("ecam_profile");
    }
    let entry = space.allocations[0];
    if (entry.segment, entry.start_bus, entry.end_bus, entry.base) != (0, 0, 255, q35_base)
        || host != 0x29c0_8086
        || decode != q35_base | 1
    {
        return Err("ecam_profile");
    }
    Ok(q35_base + (u64::from(address & 0xff00) << 4))
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct aperture {
    supported_sizes: u32,
    programmed_encoding: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct vectors {
    count: u32,
    enabled: bool,
    masked: bool,
    table: u32,
    pending: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct observation {
    // Preserve the actual links. Identical header counts alone cannot
    // establish two matching observations of a function.
    extended_words: [[u32; 32]; 2],
    command: u16,
    subsystem: u32,
    headers: u8,
    apertures: [Option<aperture>; pci::max_regions],
    msix: Option<vectors>,
    msix_unmeasured: bool,
}

fn word(read: reader<'_>, offset: u32) -> result<u32> {
    if offset > 0xffc || offset & 3 != 0 {
        return Err("bounds");
    }
    read(offset).filter(|&v| v != u32::MAX).ok_or("unavailable")
}

/// Cross-check the restored register and its attributes against the PCI scan.
/// A high half of a 64-bit BAR has no region of its own.
fn region(f: &pci::pci_function, read: reader<'_>, index: usize) -> result<pci::pci_region> {
    let r = *f.regions.get(index).ok_or("bar")?;
    if r.base == 0
        || r.base & 15 != 0
        || (index > 0 && f.regions[index - 1].wide)
        || (r.wide && index + 1 == pci::max_regions)
    {
        return Err("bar");
    }
    let offset = 0x10 + (index as u32) * 4;
    let flags = (u32::from(r.wide) * 4) | (u32::from(r.prefetchable) * 8);
    if word(read, offset)? != (r.base as u32 | flags)
        || (r.wide && word(read, offset + 4)? != (r.base >> 32) as u32)
    {
        return Err("bar_changed");
    }
    Ok(r)
}

fn validate_extent(r: pci::pci_region, size: u64) -> result<()> {
    let limit = 1u64 << if r.wide { 52 } else { 32 };
    if !size.is_power_of_two()
        || !r.base.is_multiple_of(size)
        || r.base.checked_add(size).is_none_or(|end| end > limit)
    {
        return Err("bar_extent");
    }
    Ok(())
}

/// Accept only the original 28-bit capability format. Never infer an actual
/// resource assignment from the programmed encoding on a declined display.
fn rebar(
    f: &pci::pci_function,
    read: reader<'_>,
    at: u32,
    limit: u32,
    out: &mut observation,
) -> result<()> {
    if at + 12 > limit {
        return Err("short_rebar");
    }
    let first = word(read, at + 8)?;
    let count = (first >> 5) & 7;
    if !(1..=6).contains(&count) || at + 4 + count * 8 > limit {
        return Err("rebar_count");
    }
    for i in 0..count {
        let offset = at + 4 + 8 * i;
        let cap = word(read, offset)?;
        let ctrl = if i == 0 {
            first
        } else {
            word(read, offset + 4)?
        };
        let index = (ctrl & 7) as usize;
        let programmed_encoding = ((ctrl >> 8) & 31) as u8;
        let supported_sizes = cap >> 4;
        if cap & 15 != 0
            || ctrl & !0x1fe7 != 0
            || (i != 0 && ctrl & 0xe0 != 0)
            || supported_sizes & (1u32 << programmed_encoding) == 0
        {
            return Err("rebar_encoding");
        }
        let r = region(f, read, index)?;
        let size = 1u64 << (20 + programmed_encoding);
        validate_extent(r, size)?;
        if (f.sizing == pci::pci_sizing::measured && r.length != size)
            || (f.sizing == pci::pci_sizing::declined && r.length != 0)
            || out.apertures[index].is_some()
        {
            return Err("rebar_assignment");
        }
        // Every accepted extent has already passed checked end arithmetic.
        for (previous, item) in out.apertures.iter().enumerate() {
            if let Some(other) = item {
                let base = f.regions[previous].base;
                let end = base + (1u64 << (20 + other.programmed_encoding));
                if base < r.base + size && r.base < end {
                    return Err("rebar_overlap");
                }
            }
        }
        out.apertures[index] = Some(aperture {
            supported_sizes,
            programmed_encoding,
        });
    }
    Ok(())
}

/// Extended chains need not be sorted. Collect offsets first so a displaced
/// header cannot hide inside a variable-length capability.
fn extended(f: &pci::pci_function, read: reader<'_>, out: &mut observation) -> result<()> {
    let mut seen = [0u32; max_headers];
    let mut at = 0x100;
    let mut resizable = None;
    while at != 0 {
        let count = usize::from(out.headers);
        if count == max_headers || at < 0x100 || seen[..count].contains(&at) {
            return Err("extended_chain");
        }
        let header = word(read, at)?;
        if count == 0 && header == 0 {
            return Ok(());
        }
        let id = header as u16;
        let version = (header >> 16) & 15;
        if id == 0xffff || version == 0 {
            return Err("extended_header");
        }
        if id == rebar_id && (version != 1 || resizable.replace(at).is_some()) {
            return Err("rebar_header");
        }
        out.extended_words[count / 32][count % 32] = header;
        seen[count] = at;
        out.headers += 1;
        at = header >> 20;
    }
    if let Some(at) = resizable {
        let end = seen
            .iter()
            .copied()
            .filter(|&n| n > at)
            .min()
            .unwrap_or(0x1000);
        rebar(f, read, at, end, out)?;
    }
    Ok(())
}

fn msix(f: &pci::pci_function, read: reader<'_>, at: u32) -> result<vectors> {
    if at > 0xf4
        || f.sizing != pci::pci_sizing::measured
        || f.capabilities[..usize::from(f.capability_count)]
            .iter()
            .any(|c| u32::from(c.offset) > at && u32::from(c.offset) < at + 12)
    {
        return Err("msix_extent");
    }
    let header = word(read, at)?;
    let count = ((header >> 16) & 0x7ff) + 1;
    let table = word(read, at + 4)?;
    let pending = word(read, at + 8)?;
    let span = |raw: u32, length: u32| -> result<(u64, u64)> {
        let r = region(f, read, (raw & 7) as usize)?;
        validate_extent(r, r.length)?;
        let start = u64::from(raw & !7);
        let end = start + u64::from(length);
        if end > r.length {
            return Err("msix_extent");
        }
        Ok((r.base + start, r.base + end))
    };
    let (a, b) = span(table, count * 16)?;
    let (c, d) = span(pending, count.div_ceil(64) * 8)?;
    if a < d && c < b {
        return Err("msix_overlap");
    }
    Ok(vectors {
        count,
        enabled: header >> 31 != 0,
        masked: header & (1 << 30) != 0,
        table,
        pending,
    })
}

fn sample(f: &pci::pci_function, read: reader<'_>) -> result<observation> {
    let command = word(read, 4)?;
    if f.header & 0x7f != 0
        || f.chain != pci::pci_chain::complete
        || word(read, 0)? != (u32::from(f.device) << 16 | u32::from(f.vendor))
        || word(read, 8)? != f.class
        || (word(read, 12)? >> 16) as u8 != f.header
        || command & (1 << 20) == 0
    {
        return Err("identity");
    }
    let mut out = observation {
        command: command as u16,
        subsystem: word(read, 0x2c)?,
        ..observation::default()
    };
    let mut express = false;
    let mut next = word(read, 0x34)? as u8;
    for cap in &f.capabilities[..usize::from(f.capability_count)] {
        let at = u32::from(cap.offset);
        let header = word(read, at)?;
        if next != cap.offset || header as u8 != cap.id {
            return Err("capability_changed");
        }
        next = (header >> 8) as u8;
        match cap.id {
            0x10 if express => return Err("duplicate_express"),
            0x10 => express = true,
            0x11 if out.msix.is_some() || out.msix_unmeasured => return Err("duplicate_msix"),
            // Sizing the active display is prohibited. This is independent
            // of a read-only ReBAR capability on the same function.
            0x11 if f.sizing == pci::pci_sizing::declined && f.class_code() == 3 => {
                out.msix_unmeasured = true
            }
            0x11 => out.msix = Some(msix(f, read, at)?),
            _ => {}
        }
    }
    if next != 0 {
        return Err("capability_changed");
    }
    if express {
        extended(f, read, &mut out)?;
    }
    Ok(out)
}

fn inspect(f: &pci::pci_function, read: reader<'_>) -> result<observation> {
    let first = sample(f, read)?;
    if sample(f, read)? != first {
        return Err("unstable");
    }
    Ok(first)
}
