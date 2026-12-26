//! Link state for one incarnation of the Ny proof vessel (ADR 0176).
//!
//! Both endpoints are real, task-owned IPC endpoints. Only the destination
//! receives a sigil. The host chooses the origin, bond and allowed purpose
//! before entry. No declaration from the vessel can supply those grants.

use anomalous_abi::{
    rite_link_version_1, rite_operation, rite_port_reference_v1_size, rite_status,
};

use crate::circle::circle_table;
use crate::connect::port_error;
use crate::identity::{bond_id, endpoint_id, port_id, task_identity};
use crate::ipc::{control_ipc_table, ipc_payload_capacity};
use crate::link_service::link_tables;
use crate::sigil::{control_sigil_table, sigil_reference, sigil_rights};
use crate::task::{task_state, task_table};

const classification: u64 = 1;
const granted_purpose: u32 = 7;
const reference_size: usize = rite_port_reference_v1_size as usize;

pub(super) struct link_session {
    task: task_identity,
    origin: endpoint_id,
    destination: endpoint_id,
    reference: sigil_reference,
    bond: bond_id,
    port: Option<port_id>,
    links: link_tables,
    ipc: control_ipc_table,
    sigils: control_sigil_table,
}

pub(super) struct link_result {
    pub(super) status: rite_status,
    pub(super) bytes: [u8; ipc_payload_capacity],
    pub(super) length: usize,
    pub(super) depth: usize,
    pub(super) purpose: u32,
}

const _: () = {
    assert!(reference_size == 24);
    assert!(ipc_payload_capacity == 32);
    // One per linking run, held outside the gate's transition stack.
    assert!(size_of::<link_session>() <= 10 * 1024);
};

impl link_session {
    pub(super) fn admit(
        circles: &mut circle_table,
        tasks: &task_table,
        task: task_identity,
    ) -> Result<Self, &'static str> {
        let snapshot = tasks.snapshot(task).map_err(|_| "ny_links_missing_task")?;
        let children = circles
            .snapshot(task.circle())
            .map_err(|_| "ny_links_missing_circle")?
            .children();
        if snapshot.state() != task_state::ready
            || children.tasks() != 1
            || children.endpoints() != 0
            || children.sigils() != 0
        {
            return Err("ny_links_not_ready");
        }

        let mut links = link_tables::new();
        links
            .admit_at_bring_up(task.circle(), classification, 1)
            .map_err(|_| "ny_links_exposure_failed")?;
        links
            .rule_at_bring_up(granted_purpose, classification)
            .map_err(|_| "ny_links_purpose_failed")?;

        let mut ipc = control_ipc_table::new();
        let mut sigils = control_sigil_table::new();
        let provision = (|| {
            let destination = ipc
                .create_endpoint(circles, tasks, task)
                .map_err(|_| "ny_links_destination_failed")?;
            let origin = ipc
                .create_endpoint(circles, tasks, task)
                .map_err(|_| "ny_links_origin_failed")?;
            let bond = links
                .bind_at_bring_up(origin, destination, classification)
                .map_err(|_| "ny_links_bond_failed")?;
            // Ny names these slots in this one fixture. Fail if the allocator's
            // fresh identities ever disagree with the fixture's declaration.
            if destination.slot() != 0
                || destination.generation_value() != 1
                || origin.slot() != 1
                || origin.generation_value() != 1
                || bond.slot() != 0
                || bond.generation_value() != 1
            {
                return Err("ny_links_unexpected_identity");
            }
            let reference = sigils
                .issue_root(
                    circles,
                    tasks,
                    task,
                    destination,
                    sigil_rights::send.union(sigil_rights::receive),
                )
                .map_err(|_| "ny_links_sigil_failed")?;
            Ok((destination, origin, bond, reference))
        })();
        let (destination, origin, bond, reference) = match provision {
            Ok(issued) => issued,
            Err(reason) => {
                // Issuing the sigil was the final fallible step. Only the
                // endpoints can have acquired circle children on failure.
                ipc.withdraw_receiver(circles, tasks, task)
                    .map_err(|_| "ny_links_admission_rollback_failed")?;
                return Err(reason);
            }
        };
        Ok(Self {
            task,
            origin,
            destination,
            reference,
            bond,
            port: None,
            links,
            ipc,
            sigils,
        })
    }

    pub(super) fn depth(&self) -> Result<usize, &'static str> {
        let snapshot = self
            .ipc
            .snapshot(self.destination)
            .map_err(|_| "ny_links_queue_missing")?;
        if snapshot.receiver() != self.task {
            return Err("ny_links_wrong_receiver");
        }
        Ok(snapshot.depth())
    }

    /// Called only for a copied body after rite channel admission. Keep
    /// ordinary policy denials observable as replies to the running vessel.
    pub(super) fn perform(
        &mut self,
        tasks: &task_table,
        task: task_identity,
        operation: rite_operation,
        body: &[u8],
    ) -> Result<link_result, &'static str> {
        if self.task != task
            || tasks
                .snapshot(task)
                .map_err(|_| "ny_links_stale_task")?
                .state()
                != task_state::running
        {
            return Err("ny_links_wrong_caller");
        }
        let (outcome, delivery) = match operation {
            rite_operation::port_declare => (
                self.links.declare_port(tasks, task, self.origin, body),
                None,
            ),
            rite_operation::endpoint_send => (
                self.links.send(
                    &mut self.ipc,
                    tasks,
                    &self.sigils,
                    task,
                    self.reference,
                    self.destination,
                    body,
                ),
                None,
            ),
            rite_operation::endpoint_receive => self.links.receive(
                &mut self.ipc,
                tasks,
                &self.sigils,
                task,
                self.reference,
                body,
            ),
            _ => return Err("ny_links_unknown_operation"),
        };

        let mut result = link_result {
            status: outcome.status,
            bytes: [0; ipc_payload_capacity],
            length: 0,
            depth: self.depth()?,
            purpose: outcome.purpose,
        };
        if let Some(port) = outcome.port {
            self.port = Some(port);
            result.length = reference_size;
            result.bytes[..2].copy_from_slice(&(reference_size as u16).to_le_bytes());
            result.bytes[2..4].copy_from_slice(&rite_link_version_1.to_le_bytes());
            // Bytes 4..8 are the reserved zero word.
            result.bytes[8..16].copy_from_slice(&(port.slot() as u64).to_le_bytes());
            result.bytes[16..24].copy_from_slice(&port.generation_value().to_le_bytes());
        }
        if let Some(payload) = delivery {
            let bytes = payload.as_bytes();
            result.length = bytes.len();
            result.bytes[..bytes.len()].copy_from_slice(bytes);
        }
        Ok(result)
    }

    pub(super) fn retire(
        &mut self,
        circles: &mut circle_table,
        tasks: &task_table,
    ) -> Result<(), &'static str> {
        if tasks
            .snapshot(self.task)
            .map_err(|_| "ny_links_stale_task")?
            .state()
            != task_state::exited
        {
            return Err("ny_links_retire_before_exit");
        }
        let port = self.port.ok_or("ny_links_missing_port")?;
        self.links
            .ports
            .shut(port)
            .map_err(|_| "ny_links_shut_failed")?;
        self.links
            .bonds
            .revoke(self.bond)
            .map_err(|_| "ny_links_revoke_failed")?;
        self.links
            .exposures
            .withdraw(self.task.circle())
            .map_err(|_| "ny_links_exposure_withdraw_failed")?;
        self.links
            .purposes
            .withdraw(granted_purpose)
            .map_err(|_| "ny_links_purpose_withdraw_failed")?;

        let withdrawn = self
            .sigils
            .withdraw_task(circles, tasks, self.task)
            .map_err(|_| "ny_links_sigil_withdraw_failed")?;
        let removed = self
            .ipc
            .withdraw_receiver(circles, tasks, self.task)
            .map_err(|_| "ny_links_endpoint_withdraw_failed")?;
        let sigils = self.sigils.accounting();
        let ipc = self.ipc.accounting();
        let children = circles
            .snapshot(self.task.circle())
            .map_err(|_| "ny_links_missing_circle")?
            .children();
        // Shutting stops emission but deliberately preserves the port record.
        // Inspect it before dropping this incarnation's private tables.
        if self.links.ports.live() != 1
            || self.links.ports.emit(port) != Err(port_error::shut)
            || self.links.bonds.live() != 0
            || self.links.exposures.admitted() != 0
            || self.links.purposes.ruled() != 0
            || withdrawn.bindings() != 1
            || withdrawn.revoked_lineages() != 1
            || removed.endpoints != 2
            || removed.messages != 0
            || sigils.bindings != 0
            || sigils.records != 0
            || sigils.lineages != 0
            || ipc.endpoints != 0
            || ipc.messages != 0
            || children.sigils() != 0
            || children.endpoints() != 0
        {
            return Err("ny_links_retirement_mismatch");
        }
        self.links = link_tables::new();
        self.port = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::fixture_principal_id;
    use crate::task::{synthetic_origin_metadata, task_binding, task_bounds};

    fn ready_task(circles: &mut circle_table, tasks: &mut task_table) -> task_identity {
        let circle = circles.create().expect("circle");
        let binding = task_binding::new(
            circle,
            fixture_principal_id::new(1).expect("principal"),
            synthetic_origin_metadata::human_role_fixture,
            task_bounds::new(0x1000, 0x2000, 0x1000, 0x3000, 0x4000, 0x4000).expect("bounds"),
        );
        tasks.create(circles, binding).expect("ready task")
    }

    fn prefix<const N: usize>(size: u16) -> [u8; N] {
        let mut bytes = [0; N];
        bytes[..2].copy_from_slice(&size.to_le_bytes());
        bytes[2..4].copy_from_slice(&rite_link_version_1.to_le_bytes());
        bytes
    }

    fn declaration(tag: u64) -> [u8; 32] {
        let mut bytes = prefix(32);
        bytes[8..16].copy_from_slice(&1_u64.to_le_bytes());
        bytes[16..24].copy_from_slice(&1_u64.to_le_bytes());
        bytes[24..32].copy_from_slice(&tag.to_le_bytes());
        bytes
    }

    fn request(purpose: u32) -> [u8; 24] {
        let mut bytes = prefix(24);
        bytes[4..8].copy_from_slice(&purpose.to_le_bytes());
        bytes[16..24].copy_from_slice(&1_u64.to_le_bytes());
        bytes
    }

    #[test]
    fn the_denied_read_keeps_the_exact_binary_message_until_a_permitted_retry() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let task = ready_task(&mut circles, &mut tasks);
        let mut session = link_session::admit(&mut circles, &tasks, task).expect("admit");
        let declare = rite_operation::port_declare;
        let receive = rite_operation::endpoint_receive;
        assert!(
            session
                .perform(&tasks, task, declare, &declaration(1))
                .is_err()
        );
        tasks.start(task).expect("running");
        assert!(session.retire(&mut circles, &tasks).is_err());
        let denied = session
            .perform(&tasks, task, declare, &declaration(0))
            .expect("deny");
        assert_eq!(denied.status, rite_status::denied);
        assert_eq!(denied.length, 0);
        assert_eq!(denied.bytes, [0; 32]);
        let port = session
            .perform(&tasks, task, declare, &declaration(1))
            .expect("declare");
        assert_eq!(port.status, rite_status::ok);
        assert_eq!(port.length, 24);
        let mut expected = prefix::<32>(24);
        expected[16..24].copy_from_slice(&1_u64.to_le_bytes());
        assert_eq!(port.bytes, expected);

        let mut send = prefix::<46>(40);
        send[16..24].copy_from_slice(&1_u64.to_le_bytes());
        send[24..40].copy_from_slice(&port.bytes[8..24]);
        send[40..].copy_from_slice(b"hello\0");
        let sent = session
            .perform(&tasks, task, rite_operation::endpoint_send, &send)
            .expect("send");
        assert_eq!(sent.status, rite_status::ok);
        assert_eq!(sent.depth, 1);
        let denied = session
            .perform(&tasks, task, receive, &request(99))
            .expect("refusal");
        assert_eq!(denied.status, rite_status::denied);
        assert_eq!(denied.purpose, 99);
        assert_eq!(denied.length, 0);
        assert_eq!(denied.bytes, [0; 32]);
        assert_eq!(denied.depth, 1);

        let delivered = session
            .perform(&tasks, task, receive, &request(7))
            .expect("retry");
        assert_eq!(delivered.status, rite_status::ok);
        assert_eq!(delivered.purpose, 7);
        assert_eq!(&delivered.bytes[..delivered.length], b"hello\0");
        assert_eq!(delivered.depth, 0);
        tasks.exit(task).expect("exit");
        assert!(session.perform(&tasks, task, receive, &request(7)).is_err());
        session.retire(&mut circles, &tasks).expect("retire");
        assert!(session.depth().is_err());
        assert_eq!(session.links.ports.live(), 0);
        tasks.destroy(&mut circles, task).expect("destroy task");
        circles.destroy(task.circle()).expect("destroy circle");
    }

    #[test]
    fn retirement_also_works_when_the_rite_channel_never_admitted_a_send() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let task = ready_task(&mut circles, &mut tasks);
        let other = ready_task(&mut circles, &mut tasks);
        let mut session = link_session::admit(&mut circles, &tasks, task).expect("admit");
        tasks.start(other).expect("second task running");
        let declare = rite_operation::port_declare;
        assert!(
            session
                .perform(&tasks, other, declare, &declaration(1))
                .is_err()
        );
        tasks.exit(other).expect("other exit");
        tasks
            .destroy(&mut circles, other)
            .expect("destroy other task");
        circles
            .destroy(other.circle())
            .expect("destroy other circle");
        tasks.start(task).expect("running");
        let port = session
            .perform(&tasks, task, declare, &declaration(1))
            .expect("declare");
        assert_eq!(port.status, rite_status::ok);
        assert_eq!(session.depth(), Ok(0));
        tasks.exit(task).expect("exit");
        session.retire(&mut circles, &tasks).expect("retire");
        assert!(session.depth().is_err());
        assert!(session.retire(&mut circles, &tasks).is_err());
        tasks.destroy(&mut circles, task).expect("destroy task");
        circles.destroy(task.circle()).expect("destroy circle");
    }
}
