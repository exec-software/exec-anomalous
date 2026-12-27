//! Task-bound access to the provisioned setup-state snapshot.

use super::call;
use anomalous_native_runtime::{
    program_setup_state_read_operation, program_status, setup_state_grant, setup_state_read_bytes,
};
use anomalous_program_executor::{
    flow::{setup_state_provider, setup_state_request},
    service_error,
};

pub(super) struct transport<'a> {
    pub(super) grant: Option<setup_state_grant>,
    pub(super) scratch: &'a mut [u8],
}

impl<'a> transport<'a> {
    pub(super) fn bind(self, edition_identity: [u8; 32]) -> scoped_provider<'a> {
        assert_eq!(self.scratch.len(), setup_state_read_bytes);
        scoped_provider {
            transport: self,
            edition_identity,
            attempted: false,
        }
    }
}

pub(super) struct scoped_provider<'a> {
    transport: transport<'a>,
    edition_identity: [u8; 32],
    attempted: bool,
}

impl setup_state_provider for scoped_provider<'_> {
    fn read(
        &mut self,
        request: setup_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, service_error> {
        if self.attempted
            || request.edition_identity() != self.edition_identity
            || request.sequence() != 1
        {
            return Err(service_error::refused);
        }
        let grant = self.transport.grant.ok_or(service_error::refused)?;
        self.attempted = true;
        let scratch = &mut self.transport.scratch;
        let reply = call(
            program_setup_state_read_operation,
            grant.value(),
            scratch.as_mut_ptr() as u64,
            scratch.len(),
            request.sequence() as u64,
            0,
        );
        let result = match (reply.status, reply.returned_sequence, reply.returned_length) {
            (program_status::ok, 1, length)
                if length <= setup_state_read_bytes as u64
                    && length <= destination.len() as u64 =>
            {
                let length = length as usize;
                destination[..length].copy_from_slice(&scratch[..length]);
                Ok(Some(length))
            }
            (program_status::absent, 1, 0) => Ok(None),
            _ => Err(service_error::refused),
        };
        scratch.fill(0);
        result
    }
}
