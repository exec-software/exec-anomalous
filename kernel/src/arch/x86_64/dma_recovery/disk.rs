//! ADR 0401. Two fixed commands, one slot, one owned page. Neither a
//! caller-supplied command nor a caller-supplied disk address is representable.
use super::*;

const start: u32 = 1;
const command_running: u32 = 1 << 15;
const running: u32 = active | start | command_running;
const status: u32 = first_port + 0x10;
const issue: u32 = first_port + 0x38;
const completion_polls: usize = 65_536;

// One aligned list (1 KiB), FIS area (256 bytes), command table including
// one PRD (144 bytes), and 512-byte payload inside a single 4 KiB lease.
const rx: usize = 0x400;
const table: usize = 0x500;
const payload: usize = 0x800;
const serial: &[u8; 20] = b"ANOMALOUS-AHCI-00001";
const pattern: u64 = 0x1e3d_5a78_9bb9_d6f4;
const guard: u64 = !pattern;

pub(super) trait engine: registers {
    fn set_list(&mut self, address: u32);
    fn enable_commands(&mut self, enabled: bool);
    fn issue_zero(&mut self);
    fn acknowledge(&mut self, indications: u32);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum operation {
    identify,
    read,
}

impl operation {
    fn descriptor(self, page: u32) -> [(usize, u64); 8] {
        // Header CFL=5, W=0, PRDTL=1. Register H2D FIS, command bit set.
        // LBA mode, sector seven, count one only for READ DMA EXT.
        let (fis0, fis1) = match self {
            Self::identify => (0x00ec_8027, 0),
            Self::read => (0x4000_0007_0025_8027, 1 << 32),
        };
        [
            (0, 0x0001_0005),
            (8, u64::from(page) + table as u64),
            (table, fis0),
            (table + 8, fis1),
            (table + 128, u64::from(page) + payload as u64),
            (table + 136, 511 << 32), // zero-based byte count, no IRQ
            (payload - 8, guard),
            (payload + 512, guard),
        ]
    }

    fn verify(self, dma: &dma_allocator<'_>, grant: &dma_grant) -> result<()> {
        let word = |offset| dma.read_word(grant, offset).map_err(|_| "cpu_access");
        // The controller may update PRDBC in the header, never the request.
        for (offset, mut expected) in self.descriptor(grant.physical_base() as u32) {
            if offset == 0 {
                expected |= 512 << 32;
            }
            if word(offset)? != expected {
                return Err("transfer_length_or_layout");
            }
        }
        // Register D2H, interrupt bit, DRDY/DSC, no ATA error.
        if word(rx + 0x40)? as u32 != 0x0050_4034 {
            return Err("completion_fis");
        }
        let mut data = [0u8; 512];
        for (i, chunk) in data.chunks_exact_mut(8).enumerate() {
            chunk.copy_from_slice(&word(payload + 8 * i)?.to_le_bytes());
        }
        self.validate(&data)
    }

    fn validate(self, bytes: &[u8; 512]) -> result<()> {
        match self {
            Self::identify => {
                let word = |i: usize| u16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]);
                // This exact fixture presents fixed media, DMA, LBA48,
                // 4096 sectors and a 512-byte logical and physical sector.
                if word(0) != 0x40
                    || word(49) & 0x300 != 0x300
                    || word(83) & 0xc400 != 0x4400
                    || word(86) & 0x400 == 0
                    || word(106) != 0x6000
                    || word(60) != 4096
                    || word(61) != 0
                    || word(100) != 4096
                    || (101..=103).any(|i| word(i) != 0)
                    || serial
                        .iter()
                        .enumerate()
                        .any(|(i, &b)| bytes[20 + (i ^ 1)] != b)
                {
                    return Err("disk_identity");
                }
            }
            Self::read => {
                for (i, chunk) in bytes.chunks_exact(8).enumerate() {
                    if chunk != (pattern ^ i as u64).to_le_bytes() {
                        return Err("sector_mismatch");
                    }
                }
            }
        }
        Ok(())
    }
}

fn check(io: &mut impl engine, layout: layout, bits: u32) -> result<()> {
    if inspect(io, Some(bits))? != layout {
        return Err("ownership_lost");
    }
    Ok(())
}

fn wait(io: &mut impl engine, layout: layout, bits: u32, transition: u32) -> result<()> {
    for _ in 0..poll_limit {
        let observed = io.read(command);
        if observed == bits {
            return check(io, layout, bits);
        }
        if observed != transition {
            return Err("engine_changed");
        }
        core::hint::spin_loop();
    }
    Err("engine_timeout")
}

/// Only stop an idle engine. QEMU clears PxCI on ST falling, so checking
/// completion *after* that write could fabricate a successful command.
fn stop(io: &mut impl engine, layout: layout) -> result<()> {
    check(io, layout, running)?;
    io.enable_commands(false);
    wait(io, layout, active, active | command_running)?;
    io.enable_receive(false);
    wait(io, layout, idle, idle | receive_running)
}

fn await_completion(
    io: &mut impl engine,
    layout: layout,
    op: operation,
    polls: usize,
) -> result<()> {
    // PSS accompanies the IDENTIFY PIO setup FIS, DHRS accompanies both.
    let expected = if op == operation::identify { 3 } else { 1 };
    for _ in 0..polls {
        let pending = io.read(issue);
        let indications = io.read(status);
        if io.read(command) != running || pending & !1 != 0 || indications & !expected != 0 {
            return Err("outcome_unknown");
        }
        if pending == 0 && indications == expected {
            if !io.current()
                || io.read(first_port) != layout.lists[0]
                || io.read(first_port + 4) != 0
                || io.read(fis) != layout.receivers[0]
                || io.read(fis + 4) != 0
                || io.read(first_port + 0x20) != 0x50
                || io.read(first_port + 0x30) != 0
                || io.read(first_port + 0x34) != 0
                || io.read(first_port + 0x14) != 0
            {
                return Err("outcome_unknown");
            }
            io.acknowledge(expected);
            return Ok(());
        }
        core::hint::spin_loop();
    }
    Err("outcome_unknown")
}

fn transfer(
    io: &mut impl engine,
    original: layout,
    page: u32,
    op: operation,
    polls: usize,
) -> result<()> {
    let mut published = original;
    published.lists[0] = page;
    published.receivers[0] = page + rx as u32;
    check(io, original, idle)?;
    fence(Ordering::Release);
    io.set_list(page);
    let mut interim = original;
    interim.lists[0] = page;
    check(io, interim, idle)?;
    io.set_fis(published.receivers[0]);
    check(io, published, idle)?;
    io.enable_receive(true);
    wait(io, published, active, idle | receive_enable)?;
    io.enable_commands(true);
    wait(io, published, running, active | start)?;
    io.issue_zero();
    if await_completion(io, published, op, polls).is_err() {
        // The deliberate loss case must reach the READ. An unrelated
        // IDENTIFY timeout cannot satisfy its evidence.
        return Err(match op {
            operation::identify => "identify_outcome_unknown",
            operation::read => "outcome_unknown",
        });
    }
    stop(io, published)?;
    io.set_fis(original.receivers[0]);
    check(io, interim, idle)?;
    io.set_list(original.lists[0]);
    check(io, original, idle)?;
    fence(Ordering::Acquire);
    Ok(())
}

fn execute(
    io: &mut impl engine,
    dma: &mut dma_allocator<'_>,
    grant: &mut dma_grant,
    original: layout,
    op: operation,
    polls: usize,
) -> result<()> {
    let page = grant.physical_base() as u32;
    dma.fill_and_verify(grant, 0).map_err(|_| "scrub_failed")?;
    for (offset, word) in op.descriptor(page) {
        dma.write_word(grant, offset, word)
            .map_err(|_| "prepare_failed")?;
        if dma.read_word(grant, offset) != Ok(word) {
            return Err("prepare_failed");
        }
    }
    dma.bind(grant).map_err(|_| "binding_failed")?;
    transfer(io, original, page, op, polls)?;
    // SAFETY: PxCI was observed clear with matching completion *before*
    // stopping. CR and FR cleared, all six layouts were restored and none
    // of the old pointers aliases this frame. Single owner, no hotplug.
    unsafe { dma.unbind(grant) }.map_err(|_| "unbind_failed")?;
    op.verify(dma, grant)
}

pub(super) fn exercise(
    io: &mut impl engine,
    dma: &mut dma_allocator<'_>,
    lose_read: bool,
) -> result<()> {
    let original = inspect(io, Some(running))?;
    // The measured firmware buffers all lie above the allocator's
    // bootstrap DMA window. Refuse aliases before stopping or allocating.
    if original
        .lists
        .iter()
        .chain(&original.receivers)
        .any(|&p| p < 0x0800_0000)
    {
        return Err("firmware_layout");
    }
    // A boot disk is never eligible. On the opt-in secondary, SeaBIOS
    // left an idle ATA link with both engines running on firmware memory.
    stop(io, original)?;
    let before = dma.accounting();
    let mut grant = dma.allocate(1, 1).map_err(|_| "allocation_failed")?;
    let base = grant.physical_base();
    let mut outcome = Err("grant_refused");
    if base != 0
        && base <= u64::from(u32::MAX) - (frame_size - 1)
        && grant.length() == frame_size as usize
        && original
            .lists
            .iter()
            .chain(&original.receivers)
            .all(|&p| u64::from(p) / frame_size != base / frame_size)
    {
        outcome = execute(
            io,
            dma,
            &mut grant,
            original,
            operation::identify,
            completion_polls,
        )
        .and_then(|()| {
            execute(
                io,
                dma,
                &mut grant,
                original,
                operation::read,
                if lose_read { 0 } else { completion_polls },
            )
        });
    }
    if dma.is_bound(&grant) != Ok(false) {
        // No retry and no stop write that could erase evidence of pending
        // work. Leave the whole descriptor tree charged until VM teardown.
        let held = dma.accounting();
        if dma.is_bound(&grant) != Ok(true)
            || dma.release(&mut grant) != Err(dma_error::allocator(frame_error::lease_bound))
            || dma.read_word(&grant, payload) != Err(dma_error::allocator(frame_error::lease_bound))
            || held.bound_leases != before.bound_leases + 1
            || held.free + 1 != before.free
            || held.data_owned != before.data_owned + 1
            || held.active_leases != before.active_leases + 1
            || dma.accounting() != held
        {
            return Err("quarantine_failed");
        }
        return match outcome {
            Err("identify_outcome_unknown" | "outcome_unknown") => outcome,
            _ => Err("quarantined"),
        };
    }
    dma.release(&mut grant).map_err(|_| "scrub_failed")?;
    if dma.accounting() != before {
        return Err("accounting_failed");
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arch::x86_64::dma::with_test_allocator;

    #[test]
    fn slot_zero_cannot_request_writes_or_address_adjacent_sectors() {
        for op in [operation::identify, operation::read] {
            let mut image = [0u8; 4096];
            for (off, value) in op.descriptor(0x110000) {
                image[off..off + 8].copy_from_slice(&value.to_le_bytes());
            }
            assert_eq!(
                &image[..16],
                &[5, 0, 1, 0, 0, 0, 0, 0, 0, 5, 17, 0, 0, 0, 0, 0]
            );
            assert!(image[16..table].iter().all(|&b| b == 0));
            let request_fis = &image[table..table + 20];
            if op == operation::identify {
                assert_eq!(&request_fis[..3], &[0x27, 0x80, 0xec]);
                assert!(request_fis[3..].iter().all(|&b| b == 0));
            } else {
                assert_eq!(
                    request_fis,
                    &[
                        0x27, 0x80, 0x25, 0, 7, 0, 0, 0x40, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0
                    ]
                );
            }
            assert_eq!(
                &image[table + 128..table + 144],
                &[0, 8, 17, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 1, 0, 0]
            );
        }
    }

    #[test]
    fn identify_requires_the_fixture_serial_capacity_and_sector_geometry() {
        let mut id = [0u8; 512];
        for (i, value) in [
            (0, 0x40u16),
            (49, 0xb00),
            (83, 0x7400),
            (86, 0x3400),
            (60, 4096),
            (100, 4096),
            (106, 0x6000),
        ] {
            id[2 * i..2 * i + 2].copy_from_slice(&value.to_le_bytes());
        }
        for (i, b) in serial.iter().enumerate() {
            id[20 + (i ^ 1)] = *b;
        }
        assert_eq!(operation::identify.validate(&id), Ok(()));
        for (word, mask) in [
            (0, 0x8000u16),
            (10, 1),
            (19, 1),
            (49, 0x100),
            (49, 0x200),
            (83, 0x400),
            (83, 0x8000),
            (86, 0x400),
            (60, 1),
            (61, 1),
            (100, 1),
            (101, 1),
            (102, 1),
            (103, 1),
            (106, 0x1000),
        ] {
            let mut bad = id;
            bad[2 * word] ^= mask as u8;
            bad[2 * word + 1] ^= (mask >> 8) as u8;
            assert_eq!(operation::identify.validate(&bad), Err("disk_identity"));
        }
    }

    #[test]
    fn short_transfer_fis_error_descriptor_or_either_guard_change_refuses_data() {
        with_test_allocator(|dma| {
            let mut grant = dma.allocate(1, 1).unwrap();
            let op = operation::read;
            for (at, word) in op.descriptor(grant.physical_base() as u32) {
                dma.write_word(&mut grant, at, word).unwrap();
            }
            for i in 0..64 {
                dma.write_word(&mut grant, payload + i * 8, pattern ^ i as u64)
                    .unwrap();
            }
            dma.write_word(&mut grant, 0, (512 << 32) | 0x10005)
                .unwrap();
            dma.write_word(&mut grant, rx + 0x40, 0x504034).unwrap();
            op.verify(dma, &grant).unwrap();
            for (at, bit) in [
                (0, 1 << 32),
                (8, 1),
                (rx + 0x40, 1 << 16),
                (table, 1),
                (table + 136, 1 << 32),
                (payload - 8, 1),
                (payload, 1),
                (payload + 504, 1 << 63),
                (payload + 512, 1),
            ] {
                let original = dma.read_word(&grant, at).unwrap();
                dma.write_word(&mut grant, at, original ^ bit).unwrap();
                assert!(op.verify(dma, &grant).is_err());
                dma.write_word(&mut grant, at, original).unwrap();
            }
            dma.release(&mut grant).unwrap();
        });
    }
}
