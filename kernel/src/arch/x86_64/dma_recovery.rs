//! ADRs 0400 and 0401. Separate opt-ins for empty receive recovery and
//! one fixed read on a secondary ICH9. No storage write, IRQ enable or reset.
//! Only an observed idle engine and a verified detached address retire a grant.

use super::dma::{dma_allocator, dma_error, dma_grant};
use crate::memory::physical::{frame_accounting, frame_error, frame_size};
use core::sync::atomic::{Ordering, fence};

#[cfg(not(test))]
mod hardware;
#[cfg(not(test))]
pub(super) use hardware::candidate;
mod disk;
mod permit;
#[cfg(test)]
mod tests;

const first_port: u32 = 0x100;
const fis: u32 = 0x108;
const command: u32 = 0x118;
const idle: u32 = 0x06; // SeaBIOS leaves POD and SUD set.
const receive_enable: u32 = 1 << 4;
const receive_running: u32 = 1 << 14;
const active: u32 = idle | receive_enable | receive_running;
const poll_limit: usize = 4096;

// No interface for issuing commands or providing a caller-selected port.
trait registers {
    fn current(&mut self) -> bool;
    fn read(&mut self, offset: u32) -> u32;
    fn set_fis(&mut self, base: u32);
    fn enable_receive(&mut self, enable: bool);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct layout {
    lists: [u32; 6],
    receivers: [u32; 6],
}

type result<T> = Result<T, &'static str>;

/// Certify all six ports, including the five we never write. Preserve the
/// inert firmware addresses. A zero status is required even on an empty drive.
fn stopped(io: &mut impl registers) -> result<layout> {
    inspect(io, None)
}

/// Only the privileged disk mode can request a linked first port. All
/// other ports and every interrupt and command slot must remain idle.
fn inspect(io: &mut impl registers, disk_command: Option<u32>) -> result<layout> {
    if !io.current()
        || io.read(0) != 0xc014_1f05
        || io.read(4) != 0x8000_0000
        || io.read(8) != 0
        || io.read(0x0c) != 0x3f
        || io.read(0x10) != 0x0001_0000
    {
        return Err("controller_profile");
    }
    let mut state = layout {
        lists: [0; 6],
        receivers: [0; 6],
    };
    for i in 0..6 {
        let port = first_port + i as u32 * 0x80;
        let disk = disk_command.filter(|_| i == 0);
        if disk.is_some() {
            if io.read(port + 0x28) != 0x113
                || io.read(port + 0x24) != 0x101
                || io.read(port + 0x20) != 0x50
                || io.read(port + 0x2c) != 0
            {
                return Err("disk_profile");
            }
        } else if io.read(port + 0x28) != 0 {
            return Err("occupied");
        }
        // PxIS, PxIE, PxSERR, PxSACT and PxCI. Require the exact engine
        // state at this handoff. Never acknowledge a pre-existing event.
        if io.read(port + 0x18) != disk.unwrap_or(idle)
            || [0x10, 0x14, 0x30, 0x34, 0x38]
                .iter()
                .any(|offset| io.read(port + offset) != 0)
        {
            return Err("busy");
        }
        let list = io.read(port);
        let rx = io.read(port + 8);
        if io.read(port + 4) != 0
            || io.read(port + 12) != 0
            || list & 1023 != 0
            || rx & 255 != 0
            || list >= 0x1000_0000
            || rx >= 0x1000_0000
        {
            return Err("firmware_layout");
        }
        state.lists[i] = list;
        state.receivers[i] = rx;
    }
    Ok(state)
}

struct receiving {
    original: layout,
    grant: dma_grant,
    address: u32,
    armed: bool,
}

impl receiving {
    fn bind(io: &mut impl registers, dma: &mut dma_allocator<'_>) -> result<Self> {
        let original = stopped(io)?;
        let mut grant = dma.allocate(1, 1).map_err(|_| "allocation_failed")?;
        let base = grant.physical_base();
        // Check every old pointer, even pointers into the middle of this
        // page. Aligned 1 KiB lists and 256-byte FIS areas never cross a page.
        let distinct = original
            .lists
            .iter()
            .chain(&original.receivers)
            .all(|&p| u64::from(p) / frame_size != base / frame_size);
        if !distinct
            || base == 0
            || base > u64::from(u32::MAX)
            || grant.length() != frame_size as usize
            || dma.verify(&grant, 0).is_err()
            || stopped(io) != Ok(original)
            || dma.bind(&mut grant).is_err()
        {
            dma.release(&mut grant).map_err(|_| "scrub_failed")?;
            return Err("grant_refused");
        }
        Ok(Self {
            original,
            grant,
            address: base as u32,
            armed: false,
        })
    }

    fn published(&self) -> layout {
        let mut published = self.original;
        published.receivers[0] = self.address;
        published
    }

    fn start(&mut self, io: &mut impl registers) -> result<()> {
        if self.armed || stopped(io)? != self.original {
            return Err("controller_changed");
        }
        // Coherent x86 RAM, then UC MMIO. No CPU buffer access between
        // publication and the acquire fence after the stop readback.
        fence(Ordering::Release);
        io.set_fis(self.address);
        if stopped(io)? != self.published() {
            return Err("publish_failed");
        }
        self.armed = true;
        io.enable_receive(true);
        for _ in 0..poll_limit {
            match io.read(command) {
                active if io.current() && io.read(fis) == self.address && io.read(fis + 4) == 0 => {
                    return Ok(());
                }
                bits if bits == idle | receive_enable => core::hint::spin_loop(),
                _ => return Err("start_failed"),
            }
        }
        Err("start_timeout")
    }

    /// A missing acknowledgment leaves the lease bound. A later call must
    /// revalidate this exact controller and address before doing more work.
    fn stop(&self, io: &mut impl registers, polls: usize) -> result<()> {
        if !io.current() || io.read(fis + 4) != 0 || io.read(fis) != self.address {
            return Err("ownership_lost");
        }
        let bits = io.read(command);
        // In particular, never clear FRE with ST or CR set.
        if bits & !(receive_enable | receive_running) != idle {
            return Err("ownership_lost");
        }
        // The deferred-confirmation fixture must issue a real stop request.
        // On a retry, an already clearing FR or an idle port is expected.
        if polls == 0 && bits != active {
            return Err("not_running");
        }
        if bits & receive_enable != 0 {
            io.enable_receive(false);
        }
        for _ in 0..polls {
            match io.read(command) {
                idle => {
                    if stopped(io)? != self.published() {
                        return Err("ownership_lost");
                    }
                    io.set_fis(self.original.receivers[0]);
                    return self.detached(io);
                }
                bits if bits & !(receive_enable | receive_running) == idle => {
                    core::hint::spin_loop()
                }
                _ => return Err("ownership_lost"),
            }
        }
        Err("stop_unconfirmed")
    }

    fn detached(&self, io: &mut impl registers) -> result<()> {
        if stopped(io)? != self.original {
            return Err("restore_failed");
        }
        fence(Ordering::Acquire);
        Ok(())
    }

    fn retained(&mut self, dma: &mut dma_allocator<'_>, baseline: frame_accounting) -> bool {
        let held = dma.accounting();
        held.free + 1 == baseline.free
            && held.data_owned == baseline.data_owned + 1
            && held.active_leases == baseline.active_leases + 1
            && held.bound_leases == baseline.bound_leases + 1
            && dma.is_bound(&self.grant) == Ok(true)
            && dma.release(&mut self.grant) == Err(dma_error::allocator(frame_error::lease_bound))
            && dma.accounting() == held
    }

    // An inconclusive final stop deliberately leaves the ledger record
    // bound for this boot. Dropping the opaque handle never frees the page.
    fn retire(mut self, io: &mut impl registers, dma: &mut dma_allocator<'_>) -> result<()> {
        // A refused address write may already have left the original inert
        // address installed. Once FRE was requested, however, a different
        // address means loss of ownership even if it matches the old value.
        if self.armed || self.detached(io).is_err() {
            self.stop(io, poll_limit).map_err(|_| "quarantined")?;
        }
        // SAFETY: All ports were observed idle, the complete initial layout
        // is restored, and this page aliases none of its buffer addresses.
        unsafe { dma.unbind(&mut self.grant) }.map_err(|_| "unbind_failed")?;
        // Force a nonzero release scrub even when no FIS was received.
        let dirty = dma.fill_and_verify(&mut self.grant, 0xa5);
        dma.release(&mut self.grant).map_err(|_| "scrub_failed")?;
        dirty.map_err(|_| "fill_failed")
    }
}

fn exercise(io: &mut impl registers, dma: &mut dma_allocator<'_>) -> result<()> {
    let baseline = dma.accounting();
    let mut owner = receiving::bind(io, dma)?;
    let outcome = owner.start(io).and_then(|()| {
        if !owner.retained(dma, baseline) {
            return Err("binding_failed");
        }
        // Deliberately withhold the first stop observation. QEMU can stop
        // synchronously. A command write alone must never authorize reuse.
        if owner.stop(io, 0) != Err("stop_unconfirmed") || !owner.retained(dma, baseline) {
            return Err("quarantine_failed");
        }
        Ok(())
    });
    // Once publication was possible, every exit passes through recovery.
    owner.retire(io, dma)?;
    if dma.accounting() != baseline {
        return Err("accounting_failed");
    }
    outcome
}

fn finish_probe(outcome: result<()>, unmapped: bool) -> result<()> {
    match (outcome, unmapped) {
        (result, true) => result,
        (Err("identify_outcome_unknown"), false) => Err("identify_outcome_unknown_unmap_failed"),
        (Err("outcome_unknown"), false) => Err("outcome_unknown_unmap_failed"),
        (Err("quarantined"), false) => Err("quarantined_unmap_failed"),
        (Err("unbind_failed"), false) => Err("unbind_and_unmap_failed"),
        (Err("scrub_failed"), false) => Err("scrub_and_unmap_failed"),
        (_, false) => Err("unmap_failed"),
    }
}
