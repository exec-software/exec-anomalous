//! The admitted setup program sees an object and a wall clock. Only the
//! trusted loader can carry sectors to the task's retained device extent.

use super::call;
use anomalous_document_protocol::durable::{
    durable_error, io_error, sector_io, sector_size,
    setup::{setup_identity, store},
};
use anomalous_native_runtime::{
    program_setup_clock_read_operation, program_setup_sector_flush_operation,
    program_setup_sector_read_operation, program_setup_sector_write_operation, program_status,
    service, setup_state_grant, setup_state_read_bytes,
};
use anomalous_program_executor::{
    flow::{
        setup_commit_error, setup_completion_provider, setup_state_provider, setup_state_request,
    },
    service_error,
};

pub(super) struct transport<'a> {
    pub(super) grant: Option<setup_state_grant>,
    pub(super) services: u64,
    pub(super) scratch: &'a mut [u8],
}

impl<'a> transport<'a> {
    pub(super) fn bind(self, edition_identity: [u8; 32]) -> scoped_provider<'a> {
        assert_eq!(self.scratch.len(), setup_state_read_bytes);
        scoped_provider {
            edition_identity,
            grant: self.grant,
            grants: self.services,
            unopened: Some(self.scratch),
            state: None,
            clock_attempted: false,
            commit_attempted: false,
        }
    }
}

pub(super) struct scoped_provider<'a> {
    edition_identity: [u8; 32],
    grant: Option<setup_state_grant>,
    grants: u64,
    unopened: Option<&'a mut [u8]>,
    state: Option<store<sector_transport<'a>>>,
    clock_attempted: bool,
    commit_attempted: bool,
}

impl scoped_provider<'_> {
    fn authorize(
        &self,
        request: setup_state_request,
        service: u64,
    ) -> Result<setup_state_grant, service_error> {
        if request.edition_identity() != self.edition_identity
            || request.sequence() != 1
            || self.grants & service == 0
        {
            return Err(service_error::refused);
        }
        self.grant.ok_or(service_error::refused)
    }
}

impl setup_state_provider for scoped_provider<'_> {
    fn read(
        &mut self,
        request: setup_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, service_error> {
        let grant = self.authorize(request, service::setup_state_read)?;
        let scratch = self.unopened.take().ok_or(service_error::refused)?;
        let state = store::open(sector_transport { grant, scratch }, setup_identity())
            .map_err(|_| service_error::refused)?;
        let result = state
            .snapshot()
            .map_err(|_| service_error::refused)?
            .map(|bytes| {
                let out = destination
                    .get_mut(..bytes.len())
                    .ok_or(service_error::refused)?;
                out.copy_from_slice(bytes);
                Ok(bytes.len())
            })
            .transpose()?;
        self.state = Some(state);
        Ok(result)
    }
}

impl setup_completion_provider for scoped_provider<'_> {
    fn read_wall_clock(&mut self, request: setup_state_request) -> Result<i64, service_error> {
        let grant = self.authorize(request, service::setup_clock_read)?;
        if self.clock_attempted {
            return Err(service_error::refused);
        }
        self.clock_attempted = true;
        let reply = call(
            program_setup_clock_read_operation,
            grant.value(),
            0,
            0,
            1,
            0,
        );
        if (reply.status, reply.returned_sequence) != (program_status::ok, 1) {
            return Err(service_error::refused);
        }
        Ok(reply.returned_length as i64)
    }

    fn commit(
        &mut self,
        request: setup_state_request,
        bytes: &[u8],
    ) -> Result<(), setup_commit_error> {
        self.authorize(request, service::setup_state_write)
            .map_err(|_| setup_commit_error::refused)?;
        if self.commit_attempted {
            return Err(setup_commit_error::refused);
        }
        let state = self.state.as_mut().ok_or(setup_commit_error::refused)?;
        self.commit_attempted = true;
        state.replace(bytes).map_err(|failure| match failure {
            durable_error::invalid_text | durable_error::sequence_exhausted => {
                setup_commit_error::refused
            }
            _ => setup_commit_error::outcome_unknown,
        })
    }
}

struct sector_transport<'a> {
    grant: setup_state_grant,
    scratch: &'a mut [u8],
}

impl sector_transport<'_> {
    fn transfer(
        operation: u64,
        grant: setup_state_grant,
        sector: u64,
        scratch: &mut [u8],
    ) -> Result<(), io_error> {
        let reply = call(
            operation,
            grant.value(),
            scratch.as_mut_ptr() as u64,
            sector_size,
            sector,
            0,
        );
        if (reply.status, reply.returned_sequence, reply.returned_length)
            != (program_status::ok, sector, sector_size as u64)
        {
            return Err(io_error::failed);
        }
        Ok(())
    }
}

impl sector_io for sector_transport<'_> {
    fn read_sector(&mut self, sector: u64, out: &mut [u8; sector_size]) -> Result<(), io_error> {
        let scratch = &mut self.scratch[..sector_size];
        let result = Self::transfer(
            program_setup_sector_read_operation,
            self.grant,
            sector,
            scratch,
        );
        if result.is_ok() {
            out.copy_from_slice(scratch);
        }
        scratch.fill(0);
        result
    }

    fn write_sector(&mut self, sector: u64, bytes: &[u8; sector_size]) -> Result<(), io_error> {
        let scratch = &mut self.scratch[..sector_size];
        scratch.copy_from_slice(bytes);
        let result = Self::transfer(
            program_setup_sector_write_operation,
            self.grant,
            sector,
            scratch,
        );
        scratch.fill(0);
        result
    }

    fn flush(&mut self) -> Result<(), io_error> {
        let reply = call(
            program_setup_sector_flush_operation,
            self.grant.value(),
            0,
            0,
            0,
            0,
        );
        if (reply.status, reply.returned_sequence, reply.returned_length)
            != (program_status::ok, 0, 0)
        {
            return Err(io_error::failed);
        }
        Ok(())
    }
}
