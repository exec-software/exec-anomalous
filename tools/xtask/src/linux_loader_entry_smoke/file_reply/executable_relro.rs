//! The main ELF's two private pages belong to the caller's initial mapping.
//! Verify the live reduction and the inverse change after the caller retires.

use super::*;
use zero::{physical_frame, verify_leases, words};

pub(super) const event: &str = "kernel.linux_loader_entry_test.executable_relro";
pub(super) const sequence: u64 = relro::next_sequence;
pub(super) const next_sequence: u64 = sequence + 1;
pub(super) const base: u64 = 0x4000_5000;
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
    fn verify_backing(&self, caller: u64, data: u64) -> Result<(), String> {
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
        verify_leases(&[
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
        ])
    }

    fn verify_paths(&self, record: &structured_record) -> Result<(), String> {
        let before = words::<8>(record, event, "paths_before_hex")?;
        let after = words::<8>(record, event, "paths_after_hex")?;
        let terminal = words::<8>(record, event, "paths_terminal_hex")?;
        let restored = words::<8>(record, event, "paths_restored_hex")?;
        let caller = required_number(record, event, "caller_root")?;
        let data = physical_frame(before[3]);
        self.verify_backing(caller, data)?;
        // The first sorted 2 MiB span consumes the first three user tables
        // after the root. Both leaves must have precisely this ancestry.
        for index in 0..3 {
            let expected = (caller + (index as u64 + 1) * page) | user_table;
            check(
                before[index] & !accessed == expected
                    && before[index + 4] == before[index]
                    && terminal[index + 4] == terminal[index],
                "executable RELRO changed caller-owned table ancestry",
            )?;
        }
        let previous = words::<24>(self.libc, relro::event, "paths_after_hex")?;
        let retained = words::<24>(self.libc, relro::event, "paths_terminal_hex")?;
        check(
            before[0] & previous[0] == previous[0] && terminal[0] == retained[0],
            "executable RELRO detached the shared caller PDPT from libc",
        )?;
        check(
            before[3] & !(accessed | dirty) == data | user_data
                && before[7] & !(accessed | dirty) == (data + page) | user_data,
            "executable RELRO requires two contiguous private RW/NX pages",
        )?;
        let mut reduced = before;
        reduced[3] &= !writable;
        check(
            after == reduced,
            "executable RELRO must only clear the first leaf's writable bit",
        )?;
        for index in 0..8 {
            let allowed = accessed | if index == 7 { dirty } else { 0 };
            check(
                terminal[index] & !allowed == after[index] & !allowed
                    && terminal[index] & after[index] == after[index],
                "executable RELRO changed beyond hardware use before retirement",
            )?;
        }
        let mut expected = terminal;
        expected[3] |= writable;
        check(
            restored == expected,
            "retirement did not restore exactly the executable's first writable bit",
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
            plan[25..28] == [base, 2, 3],
            "executable RELRO lies outside the initial two-page RW/NX segment",
        )?;
        check(
            words::<4>(record, event, "correlation_hex")?
                == words::<4>(self.libc, relro::event, "next_correlation_hex")?,
            "executable RELRO is detached from the observed libc successor",
        )?;
        self.verify_paths(record)?;
        let successor = &flow.boundaries[next_sequence as usize - 1];
        require_bool(successor, events[9], "returned_to_caller", false)?;
        require_number(successor, events[9], "fs_base", tls::fs_base)?;
        let pending = boundary_invocation(successor)?;
        check(
            pending.sequence() == next_sequence
                && pending.number() == 10
                && pending.arguments() == [0x6003_6000, 0x2000, 1, 0x6003_8ab0, 0x6003_8ab0, 0],
            "pending invocation after executable RELRO differs from the observed loader registers",
        )
    }
}
