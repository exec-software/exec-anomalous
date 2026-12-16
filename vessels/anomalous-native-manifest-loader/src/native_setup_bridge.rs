//! Run the read-only setup witness against durable media and release one reply.

use super::call;
use anomalous_document_protocol::durable::{
    io_error, sector_io, sector_size,
    setup::{recover, setup_identity},
};
use anomalous_native_runtime::{
    execution_report::output_budget, program_renderer_reply_write_operation,
    program_setup_sector_read_operation, program_status, service, setup_state_grant,
    setup_state_read_bytes, validate_console_text,
};
use anomalous_program_executor::{
    console_request, console_sink, error,
    flow::{setup_state_provider, setup_state_request},
    service_error,
};

pub(super) struct transport<'a> {
    pub(super) scope: Option<setup_state_grant>,
    pub(super) grants: u64,
    pub(super) scratch: &'a mut [u8],
}

impl<'a> transport<'a> {
    pub(super) fn reply_grant(&self) -> Option<setup_state_grant> {
        self.scope
            .filter(|_| self.grants & service::renderer_reply_write != 0)
    }

    pub(super) fn bind(self, edition_identity: [u8; 32]) -> scoped_reader<'a> {
        assert_eq!(self.scratch.len(), setup_state_read_bytes);
        scoped_reader {
            edition_identity,
            reader: self
                .scope
                .filter(|_| self.grants & service::setup_state_read != 0)
                .map(|grant| sector_reader {
                    grant,
                    scratch: self.scratch,
                }),
        }
    }
}

pub(super) struct scoped_reader<'a> {
    edition_identity: [u8; 32],
    reader: Option<sector_reader<'a>>,
}

impl setup_state_provider for scoped_reader<'_> {
    fn read(
        &mut self,
        request: setup_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, service_error> {
        if request.edition_identity() != self.edition_identity || request.sequence() != 1 {
            return Err(service_error::refused);
        }
        let mut reader = self.reader.take().ok_or(service_error::refused)?;
        let snapshot =
            recover(&mut reader, setup_identity()).map_err(|_| service_error::refused)?;
        let Some(bytes) = snapshot.snapshot() else {
            return Ok(None);
        };
        let out = destination
            .get_mut(..bytes.len())
            .ok_or(service_error::refused)?;
        out.copy_from_slice(bytes);
        Ok(Some(bytes.len()))
    }
}

struct sector_reader<'a> {
    grant: setup_state_grant,
    scratch: &'a mut [u8],
}

impl sector_io for sector_reader<'_> {
    fn read_sector(&mut self, sector: u64, out: &mut [u8; sector_size]) -> Result<(), io_error> {
        let scratch = &mut self.scratch[..sector_size];
        let reply = call(
            program_setup_sector_read_operation,
            self.grant.value(),
            scratch.as_mut_ptr() as u64,
            sector_size,
            sector,
            0,
        );
        let result = if (reply.status, reply.returned_sequence, reply.returned_length)
            == (program_status::ok, sector, sector_size as u64)
        {
            out.copy_from_slice(scratch);
            Ok(())
        } else {
            Err(io_error::failed)
        };
        scratch.fill(0);
        result
    }

    fn write_sector(&mut self, _: u64, _: &[u8; sector_size]) -> Result<(), io_error> {
        Err(io_error::failed)
    }

    fn flush(&mut self) -> Result<(), io_error> {
        Err(io_error::failed)
    }
}

pub(super) struct staged_reply<'a> {
    edition_identity: [u8; 32],
    grant: Option<setup_state_grant>,
    scratch: &'a mut [u8],
    bytes: usize,
}

impl<'a> staged_reply<'a> {
    pub(super) fn new(
        edition_identity: [u8; 32],
        grant: Option<setup_state_grant>,
        scratch: &'a mut [u8],
    ) -> Self {
        Self {
            edition_identity,
            grant,
            scratch: &mut scratch[..output_budget as usize],
            bytes: 0,
        }
    }

    pub(super) const fn bytes(&self) -> usize {
        self.bytes
    }

    pub(super) fn finish(self, outcome: Result<i64, error>) -> (Result<i64, error>, u64, usize) {
        let result = match (outcome, self.grant, self.bytes) {
            (Ok(0), Some(grant), bytes) if bytes != 0 => {
                let reply = call(
                    program_renderer_reply_write_operation,
                    grant.value(),
                    self.scratch.as_ptr() as u64,
                    bytes,
                    1,
                    0,
                );
                if (reply.status, reply.returned_sequence, reply.returned_length)
                    == (program_status::ok, 1, bytes as u64)
                {
                    (Ok(0), 1, bytes)
                } else {
                    (Err(error::service), 0, 0)
                }
            }
            (Ok(0), _, _) => (Err(error::service), 0, 0),
            (Ok(_), _, bytes) if bytes != 0 => (Err(error::service), 0, 0),
            (outcome, _, _) => (outcome, 0, 0),
        };
        self.scratch.fill(0);
        result
    }
}

impl console_sink for staged_reply<'_> {
    fn write(&mut self, request: console_request<'_>) -> Result<(), service_error> {
        let bytes = request.bytes();
        if self.grant.is_none()
            || self.bytes != 0
            || request.edition_identity() != self.edition_identity
            || request.sequence() != 1
            || bytes.is_empty()
            || validate_console_text(bytes).is_err()
        {
            return Err(service_error::refused);
        }
        let out = self
            .scratch
            .get_mut(..bytes.len())
            .ok_or(service_error::refused)?;
        out.copy_from_slice(bytes);
        self.bytes = bytes.len();
        Ok(())
    }
}
