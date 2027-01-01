//! xAPIC and indirect I/O APIC access. ADR 0403 corrects the register
//! interpretation in ADR 0392. Only the diagnostic can change a route.
use super::acpi::{interrupt_topology, ioapic};
#[cfg(not(test))]
mod hardware;
#[cfg(not(test))]
pub(super) use hardware::inspect;
#[cfg(all(feature = "apic_routing", not(test)))]
pub(super) use hardware::{acknowledge, exercise, install_spurious};
#[cfg(test)]
mod tests;

type result<T> = Result<T, &'static str>;
const selector: usize = 0;
const window: usize = 0x10;
const local_id: usize = 0x20;
const local_version: usize = 0x30;
#[cfg(any(test, feature = "apic_routing"))]
const masked: u32 = 1 << 16;

trait registers {
    fn read(&self, offset: usize) -> u32;
    fn write(&self, offset: usize, value: u32);
}

fn indexed(io: &impl registers, index: u32) -> u32 {
    io.write(selector, index);
    io.read(window)
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) struct identity {
    pub id: u8,
    pub local_id: u32,
    pub local_version: u32,
    pub version: u32,
    pub pins: u32,
}

/// The GSI base comes exclusively from the MADT. IOAPICVER supplies the
/// highest pin, not the count. Pin 120 would wrap the 8-bit selector.
fn identify(local: &impl registers, io: &impl registers, description: &ioapic) -> result<identity> {
    let cpu = local.read(local_id);
    let revision = local.read(local_version);
    let id = indexed(io, 0);
    let version = indexed(io, 1);
    if cpu & 0x00ff_ffff != 0
        || cpu >> 24 == 255
        || revision & 0xff == 0
        || revision & 0xff == 255
        || id & 0xf0ff_ffff != 0
        || id >> 24 != u32::from(description.id)
        || version & 0xff == 0
        || version & 0xff == 255
    {
        return Err("identity_mismatch");
    }
    let pins = 1 + ((version >> 16) & 255);
    if pins > 120 || description.interrupt_base.checked_add(pins - 1).is_none() {
        return Err("pin_range");
    }
    Ok(identity {
        id: description.id,
        local_id: cpu >> 24,
        local_version: revision,
        version: version & 255,
        pins,
    })
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) struct route {
    pub gsi: u32,
    pub pin: u32,
    pub vector: u32,
    pub low: bool,
    pub level: bool,
}

#[cfg(any(test, feature = "apic_routing"))]
impl route {
    fn word(self) -> u32 {
        self.vector | (u32::from(self.low) << 13) | (u32::from(self.level) << 15) | masked
    }
    fn index(self) -> u32 {
        0x10 + 2 * self.pin
    }
}

fn legacy(topology: &interrupt_topology, source: u8, vector: u32, pins: u32) -> result<route> {
    let overrides = topology
        .overrides
        .get(..usize::from(topology.override_count))
        .ok_or("overrides")?;
    if topology.truncated
        || topology.ioapic_count != 1
        || source >= 16
        || !(32..=254).contains(&vector)
        || overrides.iter().filter(|e| e.source == source).count() > 1
    {
        return Err("unsupported_topology");
    }
    let gsi = topology.resolve(source);
    let pin = gsi
        .checked_sub(topology.ioapics[0].interrupt_base)
        .filter(|&p| p < pins)
        .ok_or("pin_range")?;
    let flags = topology.flags_for(source);
    // ACPI MPS INTI polarity and trigger are independent two-bit fields.
    // ISA conforming means active-high and edge-triggered.
    if flags & !15 != 0 || flags & 3 == 2 || flags & 12 == 8 {
        return Err("reserved_flags");
    }
    Ok(route {
        gsi,
        pin,
        vector,
        low: flags & 3 == 3,
        level: flags & 12 == 12,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct description {
    pub controller: identity,
    pub timer: route,
    pub keyboard: route,
}

fn describe(
    topology: &interrupt_topology,
    local: &impl registers,
    io: &impl registers,
) -> result<description> {
    let controller = identify(local, io, &topology.ioapics[0])?;
    let timer = legacy(topology, 0, 32, controller.pins)?;
    let keyboard = legacy(topology, 1, 33, controller.pins)?;
    if timer.pin == keyboard.pin {
        return Err("pin_alias");
    }
    Ok(description {
        controller,
        timer,
        keyboard,
    })
}

fn selected<T>(io: &impl registers, operation: impl FnOnce() -> result<T>) -> result<T> {
    let saved = io.read(selector);
    if saved > 255 {
        return Err("selector");
    }
    let outcome = operation();
    io.write(selector, saved);
    if io.read(selector) != saved {
        return Err("selector_restore");
    }
    outcome
}

#[cfg(any(test, feature = "apic_routing"))]
fn write_checked(io: &impl registers, index: u32, value: u32) -> result<()> {
    io.write(selector, index);
    io.write(window, value);
    if indexed(io, index) != value {
        return Err("route_readback");
    }
    Ok(())
}

/// Claim only a masked, inert entry. The destination is in the high half.
/// Leave the low half masked until the caller has transferred PIC ownership.
#[cfg(any(test, feature = "apic_routing"))]
fn stage(io: &impl registers, timer: route, destination: u32) -> result<()> {
    let index = timer.index();
    if destination >= 255 || indexed(io, index) != masked || indexed(io, index + 1) != 0 {
        return Err("pin_busy");
    }
    if write_checked(io, index + 1, destination << 24)
        .and_then(|_| write_checked(io, index, timer.word()))
        .is_err()
    {
        restore(io, timer)?;
        return Err("route_readback");
    }
    Ok(())
}

#[cfg(any(test, feature = "apic_routing"))]
fn restore(io: &impl registers, timer: route) -> result<()> {
    let index = timer.index();
    write_checked(io, index, masked)
        .and_then(|_| write_checked(io, index + 1, 0))
        .map_err(|_| "route_restore")
}
