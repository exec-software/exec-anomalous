#![forbid(unsafe_code)]
//! One copied read from the task's retained, optional setup snapshot.

use anomalous_native_runtime::{program_status, setup_state_read_bytes};

use super::program_edition::{read_io, read_reply, read_request};
use crate::identity::task_identity;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum outcome {
    unread,
    absent,
    present(usize),
}

pub(super) struct state {
    identity: task_identity,
    handle: Option<u64>,
    page: u64,
    length: Option<usize>,
    observed: outcome,
    closed: bool,
}

impl state {
    pub(super) fn new(
        identity: task_identity,
        handle: Option<u64>,
        page: u64,
        length: Option<usize>,
    ) -> Option<Self> {
        if handle == Some(0)
            || page == 0
            || !page.is_multiple_of(setup_state_read_bytes as u64)
            || length.is_some_and(|length| length > setup_state_read_bytes)
        {
            return None;
        }
        Some(Self {
            identity,
            handle,
            page,
            length,
            observed: outcome::unread,
            closed: false,
        })
    }

    pub(super) const fn outcome(&self) -> outcome {
        self.observed
    }

    pub(super) const fn is_closed(&self) -> bool {
        self.closed
    }

    pub(super) fn close(&mut self) {
        self.handle = None;
        self.closed = true;
    }

    pub(super) fn read(
        &mut self,
        request: read_request,
        scratch: &mut [u8; setup_state_read_bytes],
        io: &mut impl read_io,
    ) -> read_reply {
        scratch.fill(0);
        let result = self.read_inner(request, scratch, io);
        scratch.fill(0);
        result
    }

    fn read_inner(
        &mut self,
        request: read_request,
        scratch: &mut [u8; setup_state_read_bytes],
        io: &mut impl read_io,
    ) -> read_reply {
        let reject = |status| read_reply {
            status,
            sequence: 0,
            length: 0,
        };
        if self.closed {
            return reject(program_status::closed);
        }
        if request.caller != self.identity || self.handle != Some(request.handle) {
            return reject(program_status::denied);
        }
        if request.sequence != 1
            || request.offset != 0
            || request.length != setup_state_read_bytes as u64
            || self.observed != outcome::unread
        {
            return reject(program_status::invalid);
        }
        if request.address != self.page || io.preflight(self.page, setup_state_read_bytes).is_err()
        {
            return reject(program_status::bad_address);
        }
        let Some(length) = self.length else {
            self.observed = outcome::absent;
            return read_reply {
                status: program_status::absent,
                sequence: 1,
                length: 0,
            };
        };
        if length != 0 {
            let bytes = &mut scratch[..length];
            if io.read(0, bytes) != Ok(length) {
                return reject(program_status::unavailable);
            }
            if io.publish(self.page, bytes).is_err() {
                return reject(program_status::bad_address);
            }
        }
        self.observed = outcome::present(length);
        read_reply {
            status: program_status::ok,
            sequence: 1,
            length: length as u64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{circle_id, task_id};

    const page: u64 = 0xb43000;
    const handle: u64 = 0x83;

    fn identity(generation: u64) -> task_identity {
        task_identity::new(
            task_id::try_from_parts(0, generation).unwrap(),
            circle_id::try_from_parts(0, 1).unwrap(),
        )
    }

    fn request() -> read_request {
        read_request {
            caller: identity(1),
            handle,
            address: page,
            length: setup_state_read_bytes as u64,
            sequence: 1,
            offset: 0,
        }
    }

    #[derive(Default)]
    struct audit {
        preflights: u64,
        reads: u64,
        published: u64,
        invalid_page: bool,
        broken_source: bool,
    }

    impl read_io for audit {
        fn preflight(&mut self, address: u64, length: usize) -> Result<(), ()> {
            assert_eq!((address, length), (page, setup_state_read_bytes));
            self.preflights += 1;
            if self.invalid_page { Err(()) } else { Ok(()) }
        }

        fn read(&mut self, offset: u64, destination: &mut [u8]) -> Result<usize, ()> {
            assert_eq!(offset, 0);
            assert!(self.preflights > self.reads);
            destination.fill(b'{');
            self.reads += 1;
            if self.broken_source {
                Err(())
            } else {
                Ok(destination.len())
            }
        }

        fn publish(&mut self, address: u64, bytes: &[u8]) -> Result<(), ()> {
            assert_eq!((address, bytes), (page, b"{".as_slice()));
            assert!(self.reads > self.published);
            self.published += 1;
            Ok(())
        }
    }

    #[test]
    fn identity_grant_shape_and_copy_preflight_precede_snapshot_access() {
        let mut scratch = [0x55; setup_state_read_bytes];
        let mut io = audit::default();
        let mut state = state::new(identity(1), Some(handle), page, Some(1)).unwrap();
        for (request, expected) in [
            (
                read_request {
                    caller: identity(2),
                    ..request()
                },
                program_status::denied,
            ),
            (
                read_request {
                    handle: 0x41,
                    ..request()
                },
                program_status::denied,
            ),
            (
                read_request {
                    sequence: 2,
                    ..request()
                },
                program_status::invalid,
            ),
            (
                read_request {
                    offset: 1,
                    ..request()
                },
                program_status::invalid,
            ),
            (
                read_request {
                    length: 1,
                    ..request()
                },
                program_status::invalid,
            ),
            (
                read_request {
                    address: page - 4096,
                    ..request()
                },
                program_status::bad_address,
            ),
        ] {
            let reply = state.read(request, &mut scratch, &mut io);
            assert_eq!(
                (reply.status, reply.sequence, reply.length),
                (expected, 0, 0)
            );
        }
        assert_eq!((io.preflights, io.reads, io.published), (0, 0, 0));
        io.invalid_page = true;
        assert_eq!(
            state.read(request(), &mut scratch, &mut io).status,
            program_status::bad_address
        );
        assert_eq!((io.preflights, io.reads, io.published), (1, 0, 0));
        io.invalid_page = false;
        io.broken_source = true;
        assert_eq!(
            state.read(request(), &mut scratch, &mut io).status,
            program_status::unavailable
        );
        assert_eq!(state.outcome(), outcome::unread);
        assert!(scratch.iter().all(|byte| *byte == 0));
        io.broken_source = false;
        let reply = state.read(request(), &mut scratch, &mut io);
        assert_eq!(
            (reply.status, reply.sequence, reply.length),
            (program_status::ok, 1, 1)
        );
        assert_eq!(state.outcome(), outcome::present(1));
        assert_eq!(
            state.read(request(), &mut scratch, &mut io).status,
            program_status::invalid
        );
        state.close();
        assert_eq!(
            state.read(request(), &mut scratch, &mut io).status,
            program_status::closed
        );
        assert_eq!((io.preflights, io.reads, io.published), (3, 2, 1));
    }

    #[test]
    fn missing_and_empty_are_distinct_single_acknowledgments() {
        for (length, expected, observed) in [
            (None, program_status::absent, outcome::absent),
            (Some(0), program_status::ok, outcome::present(0)),
        ] {
            let mut scratch = [0x55; setup_state_read_bytes];
            let mut io = audit::default();
            let mut ungranted = state::new(identity(1), None, page, length).unwrap();
            assert_eq!(
                ungranted.read(request(), &mut scratch, &mut io).status,
                program_status::denied
            );
            let mut granted = state::new(identity(1), Some(handle), page, length).unwrap();
            let result = granted.read(request(), &mut scratch, &mut io);
            assert_eq!(
                (result.status, result.sequence, result.length),
                (expected, 1, 0)
            );
            assert_eq!(granted.outcome(), observed);
            assert_eq!(
                granted.read(request(), &mut scratch, &mut io).status,
                program_status::invalid
            );
            assert_eq!((io.preflights, io.reads, io.published), (1, 0, 0));
            assert!(scratch.iter().all(|byte| *byte == 0));
        }
    }
}
