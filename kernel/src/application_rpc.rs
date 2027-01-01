#![cfg_attr(not(test), allow(dead_code))]
#![forbid(unsafe_code)]

//! One controller-bound request and reply between independently scheduled tasks.
//!
//! The caller of this module validates the hardware frame and retains exclusive
//! dispatch across scheduler checks, checked user copy, and publication. The
//! current scheduled task determines the caller. The retained endpoint pair
//! determines the peer and destination. Packet bytes carry application data.

use crate::application_channel::{
    application_channel, application_channel_binding, application_channel_error,
    application_packet_capacity,
};
use crate::identity::{endpoint_id, task_identity};
use crate::scheduler::scheduler_table;
use crate::task::{task_state, task_table};

pub(crate) use crate::application_channel::application_channel_receipt as rpc_receipt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum rpc_error {
    invalid_pair,
    wrong_caller,
    peer_inactive,
    unavailable,
    wrong_sequence,
    copy_failed,
    closed,
    channel(application_channel_error),
}

impl rpc_error {
    pub(crate) const fn status(self) -> u64 {
        use application_channel_error as channel_error;
        match self {
            Self::unavailable
            | Self::channel(
                channel_error::owner_exhausted
                | channel_error::backpressure
                | channel_error::empty
                | channel_error::already_delivered
                | channel_error::not_delivered,
            ) => 1,
            Self::wrong_caller
            | Self::peer_inactive
            | Self::channel(
                channel_error::wrong_binding
                | channel_error::wrong_producer
                | channel_error::wrong_service,
            ) => 2,
            Self::copy_failed | Self::channel(channel_error::copy_failed) => 3,
            Self::invalid_pair
            | Self::wrong_sequence
            | Self::channel(
                channel_error::same_task
                | channel_error::sequence_mismatch
                | channel_error::sequence_exhausted
                | channel_error::invalid_length
                | channel_error::insufficient_capacity
                | channel_error::stale_preparation,
            ) => 4,
            Self::closed | Self::channel(channel_error::closed) => 5,
        }
    }
}

impl From<application_channel_error> for rpc_error {
    fn from(error: application_channel_error) -> Self {
        Self::channel(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum rpc_phase {
    idle,
    request_queued,
    awaiting_reply(u64),
    reply_queued,
    closed,
}

enum role {
    client,
    service,
}

#[must_use = "close the request and reply pair before retiring either task"]
pub(crate) struct application_rpc {
    request: application_channel,
    reply: application_channel,
    phase: rpc_phase,
}

impl application_rpc {
    pub(crate) fn try_new(
        request_endpoint: endpoint_id,
        reply_endpoint: endpoint_id,
        client: task_identity,
        service: task_identity,
    ) -> Result<Self, rpc_error> {
        if request_endpoint.slot() == reply_endpoint.slot()
            || client.task().slot() == service.task().slot()
        {
            return Err(rpc_error::invalid_pair);
        }
        let request = application_channel_binding::try_new(request_endpoint, client, service)?;
        let reply = application_channel_binding::try_new(reply_endpoint, service, client)?;
        Ok(Self {
            request: application_channel::try_new(request)?,
            reply: application_channel::try_new(reply)?,
            phase: rpc_phase::idle,
        })
    }

    pub(crate) fn submit_request(
        &mut self,
        tasks: &task_table,
        scheduler: &scheduler_table,
        length: usize,
        read: impl FnOnce(&mut [u8]) -> Result<(), ()>,
    ) -> Result<rpc_receipt, rpc_error> {
        let caller = self.authorize(tasks, scheduler, role::client)?;
        if self.phase != rpc_phase::idle {
            return Err(rpc_error::unavailable);
        }
        let sequence = self
            .request
            .next_sequence()
            .ok_or(application_channel_error::sequence_exhausted)?;
        let receipt = submit(&mut self.request, caller, sequence, length, read)?;
        self.phase = rpc_phase::request_queued;
        Ok(receipt)
    }

    /// Complete-destination copy preflight must precede the first write.
    pub(crate) fn take_request(
        &mut self,
        tasks: &task_table,
        scheduler: &scheduler_table,
        capacity: usize,
        write: impl FnOnce(&[u8]) -> Result<(), ()>,
    ) -> Result<rpc_receipt, rpc_error> {
        let caller = self.authorize(tasks, scheduler, role::service)?;
        if self.phase != rpc_phase::request_queued {
            return Err(rpc_error::unavailable);
        }
        let prepared = self
            .request
            .prepare_delivery(self.request.binding(), caller, capacity)?;
        let receipt = self.request.consume_with(prepared, write)?;
        self.phase = rpc_phase::awaiting_reply(receipt.sequence());
        Ok(receipt)
    }

    /// The sequence must match the consumed request on this retained pair.
    /// Correlation is checked separately from the untrusted response bytes.
    pub(crate) fn submit_reply(
        &mut self,
        tasks: &task_table,
        scheduler: &scheduler_table,
        sequence: u64,
        length: usize,
        read: impl FnOnce(&mut [u8]) -> Result<(), ()>,
    ) -> Result<rpc_receipt, rpc_error> {
        let caller = self.authorize(tasks, scheduler, role::service)?;
        let rpc_phase::awaiting_reply(expected) = self.phase else {
            return Err(rpc_error::unavailable);
        };
        if sequence != expected {
            return Err(rpc_error::wrong_sequence);
        }
        let receipt = submit(&mut self.reply, caller, expected, length, read)?;
        self.phase = rpc_phase::reply_queued;
        Ok(receipt)
    }

    /// Complete-destination copy preflight must precede the first write.
    pub(crate) fn take_reply(
        &mut self,
        tasks: &task_table,
        scheduler: &scheduler_table,
        capacity: usize,
        write: impl FnOnce(&[u8]) -> Result<(), ()>,
    ) -> Result<rpc_receipt, rpc_error> {
        let caller = self.authorize(tasks, scheduler, role::client)?;
        if self.phase != rpc_phase::reply_queued {
            return Err(rpc_error::unavailable);
        }
        let prepared = self
            .reply
            .prepare_delivery(self.reply.binding(), caller, capacity)?;
        let receipt = self.reply.consume_with(prepared, write)?;
        self.phase = rpc_phase::idle;
        Ok(receipt)
    }

    /// Trusted controller teardown withdraws the pair and any pending reply.
    /// Previously delivered bytes remain in the consumer's own memory.
    pub(crate) fn close(&mut self) -> Result<u64, rpc_error> {
        let request = self.request.close(self.request.binding())?;
        let reply = self.reply.close(self.reply.binding())?;
        self.phase = rpc_phase::closed;
        Ok(u64::from(request.discarded()) + u64::from(reply.discarded()))
    }

    pub(crate) fn is_cleared(&self) -> bool {
        self.phase == rpc_phase::closed
            && self.request.storage_is_clear()
            && self.reply.storage_is_clear()
    }

    fn authorize(
        &self,
        tasks: &task_table,
        scheduler: &scheduler_table,
        role: role,
    ) -> Result<task_identity, rpc_error> {
        let binding = self.request.binding();
        let (expected, peer) = match role {
            role::client => (binding.producer(), binding.service()),
            role::service => (binding.service(), binding.producer()),
        };
        let scheduled = scheduler
            .snapshot(tasks)
            .map_err(|_| rpc_error::wrong_caller)?;
        if scheduled.current() != Some(expected)
            || scheduled.reservation().is_some()
            || !tasks
                .snapshot(expected)
                .is_ok_and(|task| task.state() == task_state::running && task.context_attached())
        {
            return Err(rpc_error::wrong_caller);
        }
        if self.phase == rpc_phase::closed {
            return Err(rpc_error::closed);
        }
        if !tasks
            .snapshot(peer)
            .is_ok_and(|task| !task.state().is_terminal() && task.context_attached())
            || scheduler.context(tasks, peer).is_err()
        {
            return Err(rpc_error::peer_inactive);
        }
        Ok(expected)
    }
}

fn submit(
    channel: &mut application_channel,
    caller: task_identity,
    sequence: u64,
    length: usize,
    read: impl FnOnce(&mut [u8]) -> Result<(), ()>,
) -> Result<rpc_receipt, rpc_error> {
    let prepared = channel.prepare_submit(channel.binding(), caller, sequence, length)?;
    let mut scratch = [0; application_packet_capacity];
    let packet = &mut scratch[..length];
    let result = match read(packet) {
        Ok(()) => channel.commit_submit(prepared, packet).map_err(Into::into),
        Err(()) => Err(rpc_error::copy_failed),
    };
    scratch.fill(0);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circle::circle_table;
    use crate::identity::fixture_principal_id;
    use crate::task::{synthetic_origin_metadata, task_binding, task_bounds};

    struct fixture {
        circles: circle_table,
        tasks: task_table,
        scheduler: scheduler_table,
        client: task_identity,
        service: task_identity,
        rpc: application_rpc,
    }

    fn make_task(circles: &mut circle_table, tasks: &mut task_table, id: u64) -> task_identity {
        let circle = circles.create().unwrap();
        let binding = task_binding::new(
            circle,
            fixture_principal_id::new(id).unwrap(),
            synthetic_origin_metadata::receiver_role_fixture,
            task_bounds::new(0x1000, 0x2000, 0x1000, 0x3000, 0x4000, 0x4000).unwrap(),
        );
        tasks.create(circles, binding).unwrap()
    }

    fn endpoint(slot: usize, generation: u64) -> endpoint_id {
        endpoint_id::try_from_parts(slot, generation).unwrap()
    }

    impl fixture {
        fn new() -> Self {
            let mut circles = circle_table::new();
            let mut tasks = task_table::new();
            let mut scheduler = scheduler_table::new(2).unwrap();
            let client = make_task(&mut circles, &mut tasks, 1);
            let service = make_task(&mut circles, &mut tasks, 2);
            for identity in [client, service] {
                scheduler.admit(&mut circles, &mut tasks, identity).unwrap();
            }
            assert_eq!(scheduler.start_next(&mut tasks).unwrap().task(), client);
            Self {
                circles,
                tasks,
                scheduler,
                client,
                service,
                rpc: application_rpc::try_new(endpoint(1, 1), endpoint(2, 1), client, service)
                    .unwrap(),
            }
        }

        fn switch(&mut self, current: task_identity) {
            self.scheduler
                .preempt_current(&mut self.tasks, current)
                .unwrap();
        }

        fn submit(&mut self, bytes: &[u8]) -> rpc_receipt {
            self.rpc
                .submit_request(&self.tasks, &self.scheduler, bytes.len(), |scratch| {
                    scratch.copy_from_slice(bytes);
                    Ok(())
                })
                .unwrap()
        }

        fn read_request(&mut self, bytes: &[u8]) -> rpc_receipt {
            self.rpc
                .take_request(&self.tasks, &self.scheduler, bytes.len(), |packet| {
                    assert_eq!(packet, bytes);
                    Ok(())
                })
                .unwrap()
        }

        fn reply(&mut self, sequence: u64, bytes: &[u8]) -> rpc_receipt {
            self.rpc
                .submit_reply(
                    &self.tasks,
                    &self.scheduler,
                    sequence,
                    bytes.len(),
                    |scratch| {
                        scratch.copy_from_slice(bytes);
                        Ok(())
                    },
                )
                .unwrap()
        }
    }

    fn no_read(_: &mut [u8]) -> Result<(), ()> {
        panic!("a refused submission attempted to copy user bytes")
    }

    fn no_write(_: &[u8]) -> Result<(), ()> {
        panic!("a refused delivery attempted to write user bytes")
    }

    #[test]
    fn exact_correlation_survives_checked_copies_and_rejects_stale_replies() {
        let mut f = fixture::new();
        let mut request = [0x80; application_packet_capacity];
        request[1] = 0;
        let reply = [0, 0xff, 9];

        for sequence in [1, 2] {
            let sent = f.submit(&request);
            assert_eq!((sent.sequence(), sent.length()), (sequence, request.len()));
            assert_eq!(
                f.rpc
                    .submit_request(&f.tasks, &f.scheduler, 1, no_read)
                    .err(),
                Some(rpc_error::unavailable)
            );
            assert_eq!(
                f.rpc.take_reply(&f.tasks, &f.scheduler, 1, no_write).err(),
                Some(rpc_error::unavailable)
            );
            f.switch(f.client);
            assert_eq!(
                f.rpc
                    .submit_reply(&f.tasks, &f.scheduler, sequence, 1, no_read)
                    .err(),
                Some(rpc_error::unavailable)
            );
            let received = f.read_request(&request);
            assert_eq!(
                (received.sequence(), received.length()),
                (sequence, request.len())
            );
            let stale = f
                .rpc
                .submit_reply(&f.tasks, &f.scheduler, sequence - 1, 1, no_read)
                .err()
                .expect("stale reply refused");
            assert_eq!(stale, rpc_error::wrong_sequence);
            assert_eq!(stale.status(), 4);
            assert_eq!(
                f.rpc
                    .take_request(&f.tasks, &f.scheduler, 1, no_write)
                    .err(),
                Some(rpc_error::unavailable)
            );
            assert_eq!(f.reply(sequence, &reply).sequence(), sequence);
            assert_eq!(
                f.rpc
                    .submit_reply(&f.tasks, &f.scheduler, sequence, 1, no_read)
                    .err(),
                Some(rpc_error::unavailable)
            );
            f.switch(f.service);
            let received = f
                .rpc
                .take_reply(&f.tasks, &f.scheduler, reply.len(), |packet| {
                    assert_eq!(packet, reply);
                    Ok(())
                })
                .unwrap();
            assert_eq!(
                (received.sequence(), received.length()),
                (sequence, reply.len())
            );
            assert!(f.rpc.request.storage_is_clear() && f.rpc.reply.storage_is_clear());
        }
    }

    #[test]
    fn length_capacity_and_copy_refusals_preserve_the_exchange_for_retry() {
        let mut f = fixture::new();
        let packet = [0x13, 0, 0xff];
        for length in [0, application_packet_capacity + 1] {
            assert_eq!(
                f.rpc
                    .submit_request(&f.tasks, &f.scheduler, length, no_read)
                    .err(),
                Some(application_channel_error::invalid_length.into())
            );
        }
        assert_eq!(
            f.rpc
                .submit_request(&f.tasks, &f.scheduler, 1, |scratch| {
                    scratch[0] = 0xff;
                    Err(())
                })
                .err(),
            Some(rpc_error::copy_failed)
        );
        assert_eq!(f.submit(&packet).sequence(), 1);
        f.switch(f.client);

        let mut destination = [0xa5; 5];
        assert_eq!(
            f.rpc
                .take_request(&f.tasks, &f.scheduler, 2, no_write)
                .err(),
            Some(application_channel_error::insufficient_capacity.into())
        );
        assert_eq!(
            f.rpc
                .take_request(&f.tasks, &f.scheduler, destination.len(), |_| Err(()))
                .err(),
            Some(application_channel_error::copy_failed.into())
        );
        assert_eq!(destination, [0xa5; 5]);
        let received = f
            .rpc
            .take_request(&f.tasks, &f.scheduler, destination.len(), |packet| {
                destination[..packet.len()].copy_from_slice(packet);
                Ok(())
            })
            .unwrap();
        assert_eq!(destination, [0x13, 0, 0xff, 0xa5, 0xa5]);
        assert_eq!(
            f.rpc
                .submit_reply(&f.tasks, &f.scheduler, received.sequence(), 1, |_| Err(()))
                .err(),
            Some(rpc_error::copy_failed)
        );
        assert_eq!(f.reply(received.sequence(), &packet).sequence(), 1);
        f.switch(f.service);

        assert_eq!(
            f.rpc.take_reply(&f.tasks, &f.scheduler, 2, no_write).err(),
            Some(application_channel_error::insufficient_capacity.into())
        );
        assert_eq!(
            f.rpc
                .take_reply(&f.tasks, &f.scheduler, packet.len(), |_| Err(()))
                .err(),
            Some(application_channel_error::copy_failed.into())
        );
        assert_eq!(
            f.rpc
                .take_reply(&f.tasks, &f.scheduler, packet.len(), |bytes| {
                    assert_eq!(bytes, packet);
                    Ok(())
                })
                .unwrap()
                .sequence(),
            1
        );
    }

    #[test]
    fn exact_current_task_has_only_its_bound_role() {
        let mut f = fixture::new();
        assert!(matches!(
            application_rpc::try_new(endpoint(1, 1), endpoint(1, 2), f.client, f.service),
            Err(rpc_error::invalid_pair)
        ));
        assert!(matches!(
            application_rpc::try_new(endpoint(1, 1), endpoint(2, 1), f.client, f.client),
            Err(rpc_error::invalid_pair)
        ));
        assert_eq!(
            f.rpc
                .take_request(&f.tasks, &f.scheduler, 1, no_write)
                .err(),
            Some(rpc_error::wrong_caller)
        );
        assert_eq!(
            f.rpc
                .submit_reply(&f.tasks, &f.scheduler, 1, 1, no_read)
                .err(),
            Some(rpc_error::wrong_caller)
        );
        f.switch(f.client);
        assert_eq!(
            f.rpc
                .submit_request(&f.tasks, &f.scheduler, 1, no_read)
                .err(),
            Some(rpc_error::wrong_caller)
        );
        assert_eq!(
            f.rpc.take_reply(&f.tasks, &f.scheduler, 1, no_write).err(),
            Some(rpc_error::wrong_caller)
        );
    }

    #[test]
    fn exited_and_recycled_clients_cannot_deliver_a_queued_request() {
        let mut f = fixture::new();
        f.submit(b"request");
        f.scheduler
            .complete_current_and_dispatch(&mut f.tasks, f.client)
            .unwrap();
        assert_eq!(
            f.rpc
                .take_request(&f.tasks, &f.scheduler, 7, no_write)
                .err(),
            Some(rpc_error::peer_inactive)
        );
        f.scheduler
            .withdraw_terminal_context(&mut f.circles, &mut f.tasks, f.client)
            .unwrap();
        f.tasks.destroy(&mut f.circles, f.client).unwrap();
        let replacement = make_task(&mut f.circles, &mut f.tasks, 3);
        assert_eq!(replacement.task().slot(), f.client.task().slot());
        assert_ne!(replacement.task(), f.client.task());
        f.scheduler
            .admit(&mut f.circles, &mut f.tasks, replacement)
            .unwrap();
        assert_eq!(
            f.rpc
                .take_request(&f.tasks, &f.scheduler, 7, no_write)
                .err(),
            Some(rpc_error::peer_inactive)
        );
        assert_eq!(f.rpc.close(), Ok(1));
        assert!(f.rpc.is_cleared());
        assert_eq!(
            f.rpc
                .take_request(&f.tasks, &f.scheduler, 7, no_write)
                .err(),
            Some(rpc_error::closed)
        );
        f.switch(f.service);
        assert_eq!(
            f.rpc
                .submit_request(&f.tasks, &f.scheduler, 1, no_read)
                .err(),
            Some(rpc_error::wrong_caller)
        );
    }

    #[test]
    fn exited_service_cannot_deliver_a_queued_reply() {
        let mut f = fixture::new();
        f.submit(b"request");
        f.switch(f.client);
        f.read_request(b"request");
        f.reply(1, b"reply");
        f.scheduler
            .complete_current_and_dispatch(&mut f.tasks, f.service)
            .unwrap();
        assert_eq!(
            f.rpc.take_reply(&f.tasks, &f.scheduler, 5, no_write).err(),
            Some(rpc_error::peer_inactive)
        );
        assert_eq!(f.rpc.close(), Ok(1));
        assert!(f.rpc.is_cleared());
    }

    #[test]
    fn close_withdraws_the_pair_at_each_exchange_phase() {
        for (phase, expected_discarded) in [(0, 0), (1, 1), (2, 0), (3, 1)] {
            let mut f = fixture::new();
            if phase >= 1 {
                f.submit(b"x");
            }
            if phase >= 2 {
                f.switch(f.client);
                f.read_request(b"x");
            }
            if phase >= 3 {
                f.reply(1, b"y");
            }
            assert_eq!(f.rpc.close(), Ok(expected_discarded));
            assert_eq!(f.rpc.close(), Ok(0));
            assert!(f.rpc.is_cleared());
            if phase >= 2 {
                assert_eq!(
                    f.rpc
                        .submit_reply(&f.tasks, &f.scheduler, 1, 1, no_read)
                        .err(),
                    Some(rpc_error::closed)
                );
            } else {
                assert_eq!(
                    f.rpc
                        .submit_request(&f.tasks, &f.scheduler, 1, no_read)
                        .err(),
                    Some(rpc_error::closed)
                );
            }
        }
    }
}
