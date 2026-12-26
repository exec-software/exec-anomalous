//! Shared evidence for writes into the initial stack or a private heap.
//! Each service verifies its own payload and the measured caller registers.

use super::*;
use anomalous_veil_protocol::request_size;
use zero::words;

pub(super) const stack_bytes: u64 = stack_end - stack_start;

pub(super) enum target {
    stack { rsp_offset: u64 },
    heap { capacity: u64 },
}

pub(super) struct journal {
    pub name: &'static str,
    pub seq: u64,
    pub address: u64,
    pub target: target,
    pub length: usize,
    pub additional: &'static [&'static str],
}

impl journal {
    fn verify_range(
        &self,
        record: &structured_record,
        boundary: &structured_record,
        plan: &[u64; plan_word_count],
    ) -> Result<(), String> {
        let address = self.address;
        let rsp_offset = match self.target {
            target::heap { capacity } => {
                // The first read writes a short payload, but the entire
                // requested extent must be in the admitted private heap.
                return check(
                    address >= libc_startup::heap_base
                        && self.length as u64 <= capacity
                        && address
                            .checked_add(capacity)
                            .is_some_and(|end| end <= libc_startup::heap_base + heap::length),
                    "read capacity escaped the private heap",
                );
            }
            target::stack { rsp_offset } => rsp_offset,
        };
        let rsp = required_number(boundary, events[9], "stack_pointer")?;
        check(
            plan[10..12] == [stack_start, stack_end]
                && plan[40..43] == [stack_start, stack_bytes / memory_frame_size, 3]
                && rsp_offset >= 8
                && rsp.checked_add(rsp_offset) == Some(address)
                && (stack_start..stack_end).contains(&rsp)
                && address
                    .checked_add(self.length as u64)
                    .is_some_and(|end| end <= stack_end),
            "stack output does not start at the measured offset above RSP on the initial RW/NX stack",
        )?;
        check(
            plan[16..40].chunks_exact(3).all(|region| {
                region[1] == 0
                    || region[1]
                        .checked_mul(memory_frame_size)
                        .and_then(|size| region[0].checked_add(size))
                        .is_some_and(|end| end <= stack_start || region[0] >= stack_end)
            }),
            "caller stack is not a unique mapping in the launch plan",
        )?;
        // The preimage is mutable caller data. Constrain its full extent without
        // substituting either initialized source bytes or an assumed zero buffer.
        decode_hex(record, self.name, "before_hex", self.length).map(|_| ())
    }

    pub(super) fn verify(
        &self,
        record: &structured_record,
        flow: &flow,
        plan: &[u64; plan_word_count],
        scenario: u64,
    ) -> Result<invocation, String> {
        let name = self.name;
        let seq = self.seq;
        let (base, size, result) = match self.target {
            target::stack { .. } => (("stack_base", stack_start), ("stack_bytes", stack_bytes), 0),
            target::heap { .. } => (
                ("heap_base", libc_startup::heap_base),
                ("heap_bytes", heap::length),
                self.length as u64,
            ),
        };
        let numbers = [
            ("sequence", seq),
            ("next_sequence", seq + 1),
            ("address", self.address),
            ("length", self.length as u64),
            base,
            size,
            ("stage_token", seq),
            ("result_bits", result),
            ("early_rejections", 1),
            ("stage_rejections", 8),
            ("completion_rejections", 4),
        ];
        let flags = [
            "committed",
            "rejections_preserved",
            "scratch_cleared",
            "stage_cleared",
        ];
        let fields = numbers
            .iter()
            .map(|(key, _)| *key)
            .chain(flags)
            .chain(self.additional.iter().copied())
            .chain([
                "before_hex",
                "stage_bytes_hex",
                "after_hex",
                "request_hex",
                "service_before_hex",
                "previous_correlation_hex",
                "correlation_hex",
                "next_correlation_hex",
            ])
            .collect::<Vec<_>>();
        require_control_header(record, name, &fields)?;
        for (field, expected) in numbers {
            require_number(record, name, field, expected)?;
        }
        for field in flags {
            require_bool(record, name, field, true)?;
        }
        check(
            flow.raw_calls() == 12 + mapping_extensions(scenario)
                && flow.pending_after(seq)
                && flow.deliveries.len() == 4,
            "staged output requires a committed reply after four file deliveries",
        )?;
        let boundary = &flow.boundaries[seq as usize - 1];
        let reply = &flow.replies[seq as usize - 1];
        let request = boundary_invocation(boundary)?;
        check(
            request.sequence() == seq
                && decode_hex(record, name, "request_hex", request_size)? == request.encode(),
            "staged output packet differs from the captured request",
        )?;
        self.verify_range(record, boundary, plan)?;
        check(
            words::<10>(record, name, "service_before_hex")?
                == [
                    u64::from_le_bytes(*b"ANFSPR01"),
                    scenario,
                    seq,
                    seq - 1,
                    close::sequence,
                    0,
                    0,
                    0,
                    u64::MAX,
                    0,
                ],
            "staged output did not preserve the closed file service state",
        )?;
        let previous = &flow.replies[seq as usize - 2];
        let prior = words::<4>(previous, events[10], "correlation_hex")?;
        let current = words::<4>(record, name, "correlation_hex")?;
        let next = words::<4>(record, name, "next_correlation_hex")?;
        check(
            words::<4>(record, name, "previous_correlation_hex")? == prior
                && words::<4>(reply, events[10], "correlation_hex")? == current
                && close::follows(prior, current)
                && close::follows(current, next),
            "staged output does not match the adjacent reply correlations",
        )?;
        Ok(request)
    }
}
