//! The loader seals the first two of its four writable pages while the
//! earlier executable and libc reductions still belong to the same caller.

use super::*;
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.interpreter_relro";
pub(super) const sequence: u64 = executable_relro::next_sequence;
pub(super) const next_sequence: u64 = sequence + 1;
pub(super) const base: u64 = 0x6003_6000;

impl executable_relro::history<'_> {
    pub(super) fn verify_interpreter(
        &self,
        record: &structured_record,
        executable: &structured_record,
        flow: &flow,
        plan: &[u64; plan_word_count],
        scenario: u64,
    ) -> Result<(), String> {
        relro::verify_reply(
            relro::protection::interpreter,
            record,
            self.write,
            flow,
            scenario,
        )?;
        check(
            plan[14] == 0x6000_0000 && plan[37..40] == [base, 4, 3],
            "interpreter RELRO lies outside the initial four-page RW/NX segment",
        )?;
        check(
            words::<4>(record, event, "correlation_hex")?
                == words::<4>(executable, executable_relro::event, "next_correlation_hex")?,
            "interpreter RELRO is detached from the observed executable successor",
        )?;
        self.verify_paths::<16>(record, Some(executable))?;
        let successor = &flow.boundaries[next_sequence as usize - 1];
        require_bool(
            successor,
            events[9],
            "returned_to_caller",
            flow.raw_calls() > next_sequence,
        )?;
        require_number(successor, events[9], "fs_base", tls::fs_base)?;
        // prlimit64 enters from the retained libc RX segment. The common
        // hardware verifier also checks its SYSCALL against the file bytes.
        let output = stack_limit::output_address(flow.profile);
        for (field, expected) in [
            ("syscall_instruction", 0x1_0011_d492),
            ("instruction_pointer", 0x1_0011_d494),
            ("rcx", 0x1_0011_d494),
            ("stack_pointer", output - 8),
            ("r11", 0x246),
        ] {
            require_number(successor, events[9], field, expected)?;
        }
        let query = boundary_invocation(successor)?;
        check(
            query.sequence() == next_sequence
                && query.number() == 302
                && query.arguments() == [0, 3, 0, output, 0, 13],
            "prlimit64 invocation differs from the observed loader registers",
        )
    }
}
