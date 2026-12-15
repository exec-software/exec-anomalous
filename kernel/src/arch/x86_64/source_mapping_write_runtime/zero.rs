//! Controlled request and copy checks for the live zero-backed graft.

use super::*;
pub(super) use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::loader_zero_observation as observation;
use anomalous_veil_protocol::invocation;
use anomalous_veil_protocol::source_mapping_zero::source_mapping_zero_request;

pub(super) const base: u64 = mapping_base + 0x4000;
const requested_bytes: u64 = 0xcd90;
const rounded_bytes: u64 = 13 * 4096;
const first: u8 = 0x3c;
const last: u8 = 0xc3;

pub(super) fn invocation_matches(request: invocation) -> bool {
    request.sequence() == 4
        && request.number() == 9
        && request.arguments() == [base, requested_bytes, 3, 0, 0, 0]
}

impl runtime {
    pub(super) fn zero_request(&self) -> source_mapping_zero_request {
        let write = self
            .write_request
            .unwrap_or_else(|| fail("zero_prior_write"));
        let retained_context = source_mapping_retained_context::new(
            self.creation.unwrap_or_else(|| fail("zero_creation")),
            self.binding,
            write.handle(),
        )
        .unwrap_or_else(|_| fail("zero_request_context"));
        source_mapping_zero_request::decode(
            self.sequence,
            self.binding,
            retained_context,
            write.previous_execute(),
            write,
            [
                self.sequence,
                write.handle().generation(),
                write.handle().incarnation(),
                self.binding.grant(),
                self.binding.length(),
                self.binding.fnv64(),
                base,
                requested_bytes,
                3,
                0,
                0,
                0,
            ],
        )
        .unwrap_or_else(|_| fail("zero_request_decode"))
    }

    #[inline(never)]
    pub(super) fn verify_zero_copies(&mut self) {
        if self.zero_ready.is_none() || self.zero_copy_verified {
            fail("zero_copy_phase");
        }
        let read = |state: &mut Self, address, bytes: &mut [u8]| {
            state
                .execution
                .copy_from_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    state.identities[0],
                    address,
                    bytes,
                )
                .unwrap_or_else(|_| fail("zero_checked_read"));
        };
        let write = |state: &mut Self, address, bytes: &[u8]| {
            state
                .execution
                .copy_to_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    state.identities[0],
                    address,
                    bytes,
                )
                .unwrap_or_else(|_| fail("zero_checked_write"));
        };
        let seam = base - 1;
        let mut pair = [0; 2];
        read(self, seam, &mut pair);
        if pair != [0x5a, first] {
            fail("zero_initial_seam");
        }
        write(self, seam, &[0x4d, 0x2e]);
        read(self, seam, &mut pair);
        if pair != [0x4d, 0x2e] {
            fail("zero_written_seam");
        }
        write(self, seam, &[0x5a, first]);
        read(self, seam, &mut pair);
        if pair != [0x5a, first] {
            fail("zero_restored_seam");
        }
        let mut tail = [0];
        read(self, base + rounded_bytes - 1, &mut tail);
        if tail != [last] {
            fail("zero_rounded_tail");
        }
        self.zero_copy_verified = true;
    }

    #[inline(never)]
    pub(super) fn emit_zero(&self, serial: &mut serial_port, original: &loader_write_observation) {
        let observed = self
            .zero_ready
            .as_ref()
            .unwrap_or_else(|| fail("zero_missing_observation"));
        if !self.zero_copy_verified
            || observed.sequence != 4
            || observed.correlation != self.correlations[3]
            || observed.write_epoch != original.mutation_epoch
            || observed.mutation_epoch <= observed.write_epoch
            || observed.caller_root != original.caller_root
            || observed.candidate_root != original.candidate_root
            || observed.base != base
            || observed.byte_length != requested_bytes
            || observed.rounded_byte_length != rounded_bytes
            || observed.page_count != 13
            || observed.replaced_pages != 2
            || observed.newly_populated_pages != 11
            || observed.verified_zero_bytes != rounded_bytes
            || observed.verified_snapshot_bytes != rw_length
            || observed.verified_source_bytes != source_length
            || observed.source_fnv64 != original.source_fnv64
            || observed.destination_fnv64 != original.destination_fnv64
        {
            fail("zero_observation_identity");
        }
        let _ = write!(
            serial,
            r#"{{"schema":1,"event":"kernel.source_mapping_zero_test.mapping","level":"info","scenario":{},"sequence":{},"write_epoch":{},"epoch":{},"caller_root":{},"candidate_root":{},"base":{},"byte_length":{},"rounded_byte_length":{},"confirmed_pages":{},"replaced_pages":{},"newly_populated_pages":{},"fresh_physical_base":{},"snapshot_physical_base":{},"verified_zero_bytes":{},"verified_snapshot_bytes":{},"verified_source_bytes":{},"source_fnv64":{},"original_destination_fnv64":{},"invalidations":2,"committed":true,"copy_roundtrip":true,"first_byte":{first},"last_byte":{last},"correlation_hex":""#,
            self.scenario,
            observed.sequence,
            observed.write_epoch,
            observed.mutation_epoch,
            observed.caller_root,
            observed.candidate_root,
            observed.base,
            observed.byte_length,
            observed.rounded_byte_length,
            observed.page_count,
            observed.replaced_pages,
            observed.newly_populated_pages,
            observed.fresh_physical_base,
            observed.snapshot_physical_base,
            observed.verified_zero_bytes,
            observed.verified_snapshot_bytes,
            observed.verified_source_bytes,
            observed.source_fnv64,
            observed.destination_fnv64,
        );
        emit_hex(serial, &observed.correlation);
        let _ = write!(serial, r#"","addresses_hex":""#);
        emit_hex(serial, &observed.addresses);
        let _ = write!(serial, r#"","paths_ready_hex":""#);
        for path in &observed.paths {
            emit_hex(serial, path);
        }
        let _ = writeln!(serial, r#""}}"#);
    }
}
