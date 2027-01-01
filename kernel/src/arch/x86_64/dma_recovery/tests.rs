extern crate std;

use super::*;
use crate::arch::x86_64::dma::with_test_allocator;

#[derive(Clone, Copy, PartialEq, Eq)]
enum fault {
    none,
    no_start,
    lost_start,
    delayed_stop,
    stuck,
    lost_owner,
    command_started,
    replaced,
    lost_restore,
    disappeared,
    pending,
    bad_status,
    replaced_after_issue,
}

struct model {
    words: [u32; 256],
    writes: std::vec::Vec<(u32, u32)>,
    fault: fault,
    stop_reads: usize,
}

const old: u32 = 0x0efe_8d00;
impl model {
    fn new(failure: fault) -> Self {
        let mut words = [0; 256];
        words[..5].copy_from_slice(&[0xc014_1f05, 0x8000_0000, 0, 63, 0x10000]);
        for port in 0..6 {
            let index = 0x40 + port * 32;
            words[index] = 0x0efe_8400 - port as u32 * 4096;
            words[index + 2] = old - port as u32 * 4096;
            words[index + 6] = idle;
        }
        Self {
            words,
            writes: std::vec::Vec::new(),
            fault: failure,
            stop_reads: 0,
        }
    }
}

impl registers for model {
    fn current(&mut self) -> bool {
        self.fault != fault::disappeared
            && !(self.fault == fault::lost_owner && self.writes.len() >= 2)
    }

    fn read(&mut self, offset: u32) -> u32 {
        assert!(offset.is_multiple_of(4));
        let value = &mut self.words[offset as usize / 4];
        if offset == command && *value == idle | receive_running {
            self.stop_reads += 1;
            if self.fault == fault::delayed_stop && self.stop_reads == 4 {
                *value = idle;
            }
        }
        *value
    }

    fn set_fis(&mut self, base: u32) {
        assert_eq!(self.read(command), idle, "address change before stop");
        self.writes.push((fis, base));
        if (base == old && self.fault == fault::lost_restore)
            || (base != old && self.fault == fault::lost_start)
        {
            return;
        }
        self.words[fis as usize / 4] = base;
    }

    fn enable_receive(&mut self, enable: bool) {
        let cmd = self.read(command);
        assert_eq!(cmd & !(receive_enable | receive_running), idle);
        if self.words[0x128 / 4] == 0 || enable {
            assert_ne!(self.read(fis), old);
        }
        self.writes
            .push((command, if enable { idle | receive_enable } else { idle }));
        if enable && self.fault == fault::replaced {
            self.words[fis as usize / 4] = 0x10000;
        }
        self.words[command as usize / 4] = match (enable, self.fault) {
            (true, fault::no_start) => idle | receive_enable,
            (true, fault::command_started) => active | 1,
            (true, _) => active,
            (false, fault::delayed_stop | fault::stuck) => idle | receive_running,
            (false, _) => idle,
        };
    }
}

#[test]
fn bind_precedes_publication_and_the_deferred_stop_restores_every_word() {
    for mode in [fault::none, fault::delayed_stop] {
        with_test_allocator(|dma| {
            let mut io = model::new(mode);
            let original = io.words;
            let before = dma.accounting();
            exercise(&mut io, dma).unwrap();
            assert_eq!(io.words, original);
            assert_eq!(dma.accounting(), before);
            assert_eq!(
                io.writes,
                [(fis, 3 * 4096), (command, 0x16), (command, 6), (fis, old)]
            );
            if mode == fault::delayed_stop {
                assert_eq!(io.stop_reads, 4);
            }
        });
    }
}

#[test]
fn refusal_on_any_port_precedes_allocation_and_writes() {
    with_test_allocator(|dma| {
        let before = dma.accounting();
        for offset in [
            0, 4, 8, 12, 16, 0x100, 0x104, 0x108, 0x10c, 0x110, 0x114, 0x118, 0x128, 0x130, 0x134,
            0x138, 0x3a8,
        ] {
            let mut io = model::new(fault::none);
            io.words[offset / 4] ^= 1;
            assert!(
                exercise(&mut io, dma).is_err(),
                "accepted offset {offset:x}"
            );
            assert!(io.writes.is_empty());
            assert_eq!(dma.accounting(), before);
        }
        let mut io = model::new(fault::disappeared);
        assert_eq!(exercise(&mut io, dma), Err("controller_profile"));
        assert!(io.writes.is_empty());
        // A stale address on a different port points into the chosen page.
        let mut io = model::new(fault::none);
        io.words[0x388 / 4] = 3 * 4096 + 512;
        assert_eq!(exercise(&mut io, dma), Err("grant_refused"));
        assert!(io.writes.is_empty());
        assert_eq!(dma.accounting(), before);
    });
}

#[test]
fn failed_publication_and_start_can_be_unwound_only_after_verified_detachment() {
    for (mode, reason) in [
        (fault::lost_start, "publish_failed"),
        (fault::no_start, "start_timeout"),
    ] {
        with_test_allocator(|dma| {
            let before = dma.accounting();
            let mut io = model::new(mode);
            let original = io.words;
            assert_eq!(exercise(&mut io, dma), Err(reason));
            assert_eq!(io.words, original);
            assert_eq!(dma.accounting(), before);
        });
    }
}

#[test]
fn unconfirmed_stop_preserves_the_binding_and_blocks_new_cpu_access_until_retry() {
    with_test_allocator(|dma| {
        let mut io = model::new(fault::stuck);
        let before = dma.accounting();
        let mut owner = receiving::bind(&mut io, dma).unwrap();
        owner.start(&mut io).unwrap();
        assert_eq!(owner.stop(&mut io, 3), Err("stop_unconfirmed"));
        assert_eq!(io.stop_reads, 3);
        assert!(owner.retained(dma, before));
        assert!(dma.verify(&owner.grant, 0).is_err());
        assert!(dma.fill_and_verify(&mut owner.grant, 0).is_err());
        assert_eq!(io.writes.len(), 3);
        io.fault = fault::delayed_stop;
        owner.retire(&mut io, dma).unwrap();
        assert_eq!(dma.accounting(), before);
    });
}

#[test]
fn a_return_to_the_original_address_without_our_stop_is_not_a_receipt() {
    with_test_allocator(|dma| {
        let mut io = model::new(fault::none);
        let before = dma.accounting();
        let mut owner = receiving::bind(&mut io, dma).unwrap();
        owner.start(&mut io).unwrap();
        assert_eq!(owner.start(&mut io), Err("controller_changed"));
        io.words[command as usize / 4] = idle;
        io.words[fis as usize / 4] = old;
        assert_eq!(owner.retire(&mut io, dma), Err("quarantined"));
        assert_eq!(dma.accounting().bound_leases, before.bound_leases + 1);
        assert_eq!(io.writes.len(), 2);
    });
}

#[test]
fn irreversible_uncertainty_never_returns_the_old_frame_to_the_free_list() {
    for mode in [
        fault::stuck,
        fault::lost_owner,
        fault::command_started,
        fault::replaced,
        fault::lost_restore,
    ] {
        with_test_allocator(|dma| {
            let mut io = model::new(mode);
            let before = dma.accounting();
            assert_eq!(exercise(&mut io, dma), Err("quarantined"));
            let after = dma.accounting();
            assert_eq!(after.free + 1, before.free);
            assert_eq!(after.bound_leases, before.bound_leases + 1);
            let mut other = dma.allocate(1, 1).unwrap();
            assert_ne!(other.physical_base(), u64::from(io.writes[0].1));
            dma.release(&mut other).unwrap();
            assert_eq!(dma.accounting(), after);
            if mode == fault::stuck {
                assert!(io.stop_reads <= poll_limit + 3);
                assert_eq!(io.writes.len(), 3);
            }
            if matches!(
                mode,
                fault::command_started | fault::lost_owner | fault::replaced
            ) {
                assert_eq!(io.writes.len(), 2);
            }
        });
    }
}

#[test]
fn an_unsolicited_idle_transition_cannot_count_as_a_deferred_stop() {
    with_test_allocator(|dma| {
        let before = dma.accounting();
        let mut io = model::new(fault::none);
        let mut owner = receiving::bind(&mut io, dma).unwrap();
        owner.start(&mut io).unwrap();
        io.words[command as usize / 4] = idle;
        assert_eq!(owner.stop(&mut io, 0), Err("not_running"));
        assert_eq!(io.writes.len(), 2);
        assert!(owner.retained(dma, before));
        owner.retire(&mut io, dma).unwrap();
        assert_eq!(dma.accounting(), before);
    });
}

#[test]
fn an_unmap_failure_does_not_hide_a_quarantined_frame() {
    assert_eq!(finish_probe(Ok(()), false), Err("unmap_failed"));
    assert_eq!(finish_probe(Err("quarantined"), true), Err("quarantined"));
    assert_eq!(
        finish_probe(Err("quarantined"), false),
        Err("quarantined_unmap_failed")
    );
    assert_eq!(
        finish_probe(Err("scrub_failed"), false),
        Err("scrub_and_unmap_failed")
    );
}

impl model {
    fn disk(failure: fault) -> Self {
        let mut io = Self::new(failure);
        io.words[0x118 / 4] = 0xc017;
        io.words[0x120 / 4] = 0x50;
        io.words[0x124 / 4] = 0x101;
        io.words[0x128 / 4] = 0x113;
        io
    }
}

impl disk::engine for model {
    fn set_list(&mut self, address: u32) {
        assert_eq!(self.read(command), idle);
        self.writes.push((first_port, address));
        self.words[first_port as usize / 4] = address;
    }

    fn enable_commands(&mut self, enabled: bool) {
        assert_eq!(self.read(0x138), 0, "stop would erase a pending request");
        assert_eq!(self.read(command), if enabled { active } else { 0xc017 });
        self.writes
            .push((command, if enabled { 0x17 } else { 0x16 }));
        self.words[command as usize / 4] = if enabled { 0xc017 } else { active };
    }

    fn issue_zero(&mut self) {
        assert_eq!(self.read(command), 0xc017);
        assert_eq!(self.read(first_port), 3 * 4096);
        assert_eq!(self.read(fis), 3 * 4096 + 1024);
        self.writes.push((0x138, 1));
        match self.fault {
            fault::pending => self.words[0x138 / 4] = 1,
            fault::bad_status => self.words[0x110 / 4] = 1 << 30,
            fault::replaced_after_issue => {
                self.words[0x110 / 4] = 3;
                self.words[0x104 / 4] = 1;
            }
            _ => self.words[0x110 / 4] = 3,
        }
    }

    fn acknowledge(&mut self, indications: u32) {
        assert_eq!(self.read(0x110), indications);
        self.writes.push((0x110, indications));
        self.words[0x110 / 4] = 0;
    }
}

#[test]
fn disk_refuses_pending_work_wrong_media_and_other_links_before_stopping_firmware() {
    with_test_allocator(|dma| {
        let before = dma.accounting();
        for offset in [
            4, 8, 0x104, 0x10c, 0x110, 0x114, 0x118, 0x120, 0x124, 0x128, 0x12c, 0x130, 0x134,
            0x138, 0x1a8, 0x3a8,
        ] {
            let mut io = model::disk(fault::none);
            io.words[offset / 4] ^= 1;
            assert!(
                disk::exercise(&mut io, dma, false).is_err(),
                "accepted {offset:x}"
            );
            assert!(io.writes.is_empty());
            assert_eq!(dma.accounting(), before);
        }
    });
}

#[test]
fn lost_issue_or_ownership_never_allows_stop_retry_or_reallocation() {
    for failure in [
        fault::pending,
        fault::bad_status,
        fault::replaced_after_issue,
    ] {
        with_test_allocator(|dma| {
            let before = dma.accounting();
            let mut io = model::disk(failure);
            assert_eq!(
                disk::exercise(&mut io, dma, false),
                Err("identify_outcome_unknown")
            );
            assert_eq!(io.writes.last(), Some(&(0x138, 1)));
            assert_eq!(dma.accounting().bound_leases, before.bound_leases + 1);
            let mut other = dma.allocate(1, 1).unwrap();
            assert_ne!(other.physical_base(), 3 * 4096);
            dma.release(&mut other).unwrap();
        });
    }
}

#[test]
fn a_clear_slot_alone_cannot_fabricate_identify_or_issue_the_read() {
    with_test_allocator(|dma| {
        let before = dma.accounting();
        let mut io = model::disk(fault::none);
        let mut original = io.words;
        original[0x118 / 4] = idle;
        // This model acknowledges the command but never writes PRDBC or data.
        assert_eq!(
            disk::exercise(&mut io, dma, false),
            Err("transfer_length_or_layout")
        );
        assert_eq!(
            io.writes
                .iter()
                .filter(|&&(offset, _)| offset == 0x138)
                .count(),
            1
        );
        assert_eq!(io.words, original);
        assert_eq!(dma.accounting(), before);
    });
}
