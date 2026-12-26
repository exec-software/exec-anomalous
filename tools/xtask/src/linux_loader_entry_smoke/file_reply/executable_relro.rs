//! Both the main ELF and interpreter belong to the caller's initial mapping.
//! Verify the live reduction and the inverse change after the caller retires.

use super::*;
use zero::{physical_frame, verify_leases, words};

pub(super) const event: &str = "kernel.linux_loader_entry_test.executable_relro";
pub(super) const sequence: u64 = relro::next_sequence;
pub(super) const next_sequence: u64 = sequence + 1;
pub(super) fn base(profile: program_profile) -> u64 {
    match profile {
        program_profile::true_program => 0x4000_5000,
        program_profile::echo => 0x4000_8000,
        program_profile::cat => 0x4000_9000,
    }
}

const page: u64 = memory_frame_size;
const writable: u64 = 1 << 1;
const accessed: u64 = 1 << 5;
const dirty: u64 = 1 << 6;
const user_table: u64 = 0x207;
const user_data: u64 = (1 << 63) | user_table;

pub(super) struct history<'a> {
    pub(super) write: &'a structured_record,
    pub(super) zero: &'a structured_record,
    pub(super) anonymous: &'a structured_record,
    pub(super) libc: &'a structured_record,
}

impl history<'_> {
    pub(super) fn verify_backing(
        &self,
        caller: u64,
        data: u64,
        interpreter: Option<u64>,
        additional: &[(u64, u64)],
    ) -> Result<(), String> {
        let prior = words::<20>(self.write, write::event, "paths_ready_hex")?;
        let primary = required_number(self.write, write::event, "candidate_root")?;
        let source = required_number(self.zero, zero::event, "verified_source_bytes")?;
        // The published directory and both leaf tables sit in the five-frame
        // primary arena. Its private PDPT is absent from the live graft.
        check(
            [prior[1], prior[2], prior[10]].map(physical_frame)
                == [primary + 2 * page, primary + 3 * page, primary + 4 * page],
            "executable RELRO lost the primary graft's table arena",
        )?;
        // The initial root has three branches (main, interpreter, stack).
        // Main and interpreter share their first two levels.
        let mut leases = vec![
            (caller, 8 * page),
            (data, 2 * page),
            (primary, 5 * page),
            (physical_frame(prior[3]), source.div_ceil(page) * page),
            (
                required_number(self.zero, zero::event, "fresh_physical_base")?,
                required_number(self.zero, zero::event, "rounded_byte_length")?,
            ),
            (
                required_number(self.zero, zero::event, "snapshot_physical_base")?,
                6 * page,
            ),
            (
                required_number(self.anonymous, owned_rw::event, "table_base")?,
                4 * page,
            ),
            (
                required_number(self.anonymous, owned_rw::event, "data_base")?,
                2 * page,
            ),
        ];
        if let Some(start) = interpreter {
            leases.push((start, 4 * page));
        }
        leases.extend_from_slice(additional);
        verify_leases(&leases)
    }

    pub(super) fn verify_paths<const N: usize>(
        &self,
        record: &structured_record,
        executable: Option<&structured_record>,
    ) -> Result<(), String> {
        // The first two branches share their PDPT and directory. Their
        // separate leaf tables follow in sorted virtual-address order.
        let (name, protected, table) = if executable.is_some() {
            (interpreter_relro::event, 2, 4)
        } else {
            (event, 1, 3)
        };
        let before = words::<N>(record, name, "paths_before_hex")?;
        let after = words::<N>(record, name, "paths_after_hex")?;
        let terminal = words::<N>(record, name, "paths_terminal_hex")?;
        let restored = words::<N>(record, name, "paths_restored_hex")?;
        let caller = required_number(record, name, "caller_root")?;
        let data = physical_frame(before[3]);
        if let Some(main) = executable {
            let previous = words::<8>(main, event, "paths_after_hex")?;
            let retained = words::<8>(main, event, "paths_terminal_hex")?;
            self.verify_backing(caller, physical_frame(previous[3]), Some(data), &[])?;
            check(
                (0..2).all(|i| before[i] & previous[i] == previous[i])
                    && terminal[..2] == retained[..2],
                "interpreter RELRO detached the shared caller tables from the executable",
            )?;
        } else {
            self.verify_backing(caller, data, None, &[])?;
            let previous = words::<24>(self.libc, relro::event, "paths_after_hex")?;
            let retained = words::<24>(self.libc, relro::event, "paths_terminal_hex")?;
            check(
                before[0] & previous[0] == previous[0] && terminal[0] == retained[0],
                "executable RELRO detached the shared caller PDPT from libc",
            )?;
        }
        for (index, offset) in [1, 2, table].into_iter().enumerate() {
            check(
                before[index] & !accessed == (caller + offset * page) | user_table,
                "RELRO changed caller-owned table ancestry",
            )?;
        }
        let mut reduced = before;
        let mut expected = terminal;
        for index in 0..N / 4 {
            let start = index * 4;
            let leaf = start + 3;
            check(
                before[start..leaf] == before[..3]
                    && terminal[start..leaf] == terminal[..3]
                    && before[leaf] & !(accessed | dirty)
                        == (data + index as u64 * page) | user_data,
                "caller RELRO requires contiguous private RW/NX pages with shared ancestry",
            )?;
            if index < protected {
                reduced[leaf] &= !writable;
                expected[leaf] |= writable;
            }
        }
        check(
            after == reduced,
            "caller RELRO must only clear the admitted leaves' writable bits",
        )?;
        for index in 0..N {
            let allowed = accessed
                | if index % 4 == 3 && index / 4 >= protected {
                    dirty
                } else {
                    0
                };
            check(
                terminal[index] & !allowed == after[index] & !allowed
                    && terminal[index] & after[index] == after[index],
                "caller RELRO changed beyond hardware use before retirement",
            )?;
        }
        check(
            restored == expected,
            "retirement did not restore exactly the caller's admitted writable bits",
        )
    }

    pub(super) fn verify(
        &self,
        record: &structured_record,
        flow: &flow,
        plan: &[u64; plan_word_count],
        scenario: u64,
    ) -> Result<(), String> {
        relro::verify_reply(
            relro::protection::executable,
            record,
            self.write,
            flow,
            scenario,
        )?;
        check(
            plan[25..28] == [base(flow.profile), 2, 3],
            "executable RELRO lies outside the initial two-page RW/NX segment",
        )?;
        check(
            words::<4>(record, event, "correlation_hex")?
                == words::<4>(self.libc, relro::event, "next_correlation_hex")?,
            "executable RELRO is detached from the observed libc successor",
        )?;
        self.verify_paths::<8>(record, None)?;
        let successor = &flow.boundaries[next_sequence as usize - 1];
        require_bool(
            successor,
            events[9],
            "returned_to_caller",
            flow.raw_calls() > next_sequence,
        )?;
        require_number(successor, events[9], "fs_base", tls::fs_base)?;
        let pending = boundary_invocation(successor)?;
        check(
            pending.sequence() == next_sequence
                && pending.number() == 10
                && pending.arguments() == [0x6003_6000, 0x2000, 1, 0x6003_8ab0, 0x6003_8ab0, 0],
            "invocation after executable RELRO differs from the observed loader registers",
        )
    }
}
