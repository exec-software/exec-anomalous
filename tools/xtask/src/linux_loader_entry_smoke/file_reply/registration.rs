//! Shared evidence for caller addresses retained until supervised retirement.

use super::*;
use anomalous_veil_protocol::request_size;
use zero::words;

pub(super) struct proof {
    pub event: &'static str,
    pub sequence: u64,
    pub span: (u64, u64),
    pub previous_event: &'static str,
    pub previous_correlation: &'static str,
    pub fields: &'static [&'static str],
}

impl proof {
    pub(super) fn verify(
        &self,
        record: &structured_record,
        prior: &structured_record,
        anonymous: &structured_record,
        flow: &flow,
        scenario: u64,
    ) -> Result<(invocation, u64), String> {
        let event = self.event;
        let sequence = self.sequence;
        let numbers = [
            ("sequence", sequence),
            ("next_sequence", sequence + 1),
            ("address", self.span.0),
            ("fs_base", tls::fs_base),
            ("stage_attempts", 3),
            ("stage_rejections", 2),
            ("completion_rejections", 2),
        ];
        let flags = [
            "committed",
            "request_memory_preserved",
            "rejection_preserved",
            "registration_retired",
            "private_mapping_released",
            "supervised_retirement",
        ];
        let fields = numbers
            .into_iter()
            .map(|(field, _)| field)
            .chain(flags)
            .chain(self.fields.iter().copied())
            .chain([
                "anonymous_base",
                "anonymous_candidate_root",
                "caller_root",
                "physical_address",
                "path_hex",
                "retirement_path_hex",
                self.previous_correlation,
                "correlation_hex",
                "next_correlation_hex",
                "request_hex",
                "service_before_hex",
            ])
            .collect::<Vec<_>>();
        require_control_header(record, event, &fields)?;
        for (field, expected) in numbers {
            require_number(record, event, field, expected)?;
        }
        for field in flags {
            require_bool(record, event, field, true)?;
        }
        check(
            flow.raw_calls() == 12 + mapping_extensions(scenario) && flow.pending_after(sequence),
            "registration lacks an exact reply and a subsequent invocation",
        )?;
        let boundary = &flow.boundaries[sequence as usize - 1];
        let reply = &flow.replies[sequence as usize - 1];
        let successor = &flow.boundaries[sequence as usize];
        let request = boundary_invocation(boundary)?;
        let acknowledged = required_number(prior, self.previous_event, "sequence")?;
        require_number(boundary, events[9], "fs_base", tls::fs_base)?;
        require_bool(boundary, events[9], "returned_to_caller", true)?;
        require_number(successor, events[9], "fs_base", tls::fs_base)?;
        require_bool(
            successor,
            events[9],
            "returned_to_caller",
            flow.raw_calls() > sequence + 1,
        )?;
        check(
            decode_hex(record, event, "request_hex", request_size)? == request.encode(),
            "registration staging packet differs from the captured request",
        )?;
        check(
            words::<10>(record, event, "service_before_hex")?
                == [
                    u64::from_le_bytes(*b"ANFSPR01"),
                    scenario,
                    sequence,
                    acknowledged,
                    close::sequence,
                    0,
                    0,
                    0,
                    u64::MAX,
                    0,
                ],
            "registration did not preserve the closed file service state",
        )?;
        let previous = words::<4>(prior, self.previous_event, "correlation_hex")?;
        let current = words::<4>(record, event, "correlation_hex")?;
        let next = words::<4>(record, event, "next_correlation_hex")?;
        check(
            words::<4>(record, event, self.previous_correlation)? == previous
                && words::<4>(prior, self.previous_event, "next_correlation_hex")? == current
                && words::<4>(reply, events[10], "correlation_hex")? == current
                && close::follows(previous, current)
                && close::follows(current, next),
            "registration reply or successor lacks an exact fresh correlation",
        )?;
        owned_rw::verify_second_page(
            record,
            event,
            anonymous,
            self.span,
            "physical_address",
            &["path_hex", "retirement_path_hex"],
        )?;
        Ok((request, acknowledged))
    }
}
