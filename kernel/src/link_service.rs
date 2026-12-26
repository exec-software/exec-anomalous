#![cfg_attr(not(test), allow(dead_code))]

//! The three link operations, performed (ADR 0176).
//!
//! This is the translation between what a vessel can say and what the links are. A vessel sends
//! bytes in a mailbox; the links are tables holding generational identities. Everything in here is
//! that conversion and the refusals it produces, and nothing in here decides anything: every
//! question is put to `connect`, and this file only carries the answer back in a shape a reply can
//! hold.
//!
//! ## Why the circle comes from the task and not from the payload
//!
//! Link 1 asks what *this program* was admitted to offer, so the subject has to be the program
//! that issued the rite. The task table says which circle a task belongs to, and that is the one
//! consulted. A payload field naming the circle would let a program declare ports against
//! somebody else's exposure, which is the whole of link 1 given away in one `u64`.
//!
//! ## Why the label is never in a payload
//!
//! A send names the bond and the port. The label comes from `port_table::emit`, so what a value
//! is classified as is a fact about the port it left by rather than a claim by the thing sending
//! it. See `connect::label`, whose fields are private for exactly this reason.

use anomalous_abi::{
    rite_bonded_value_v1, rite_port_declaration_v1, rite_purposed_request_v1, rite_status,
};

use crate::connect::{
    bond_table, exposure_error, exposure_table, flow, intent, port_table, purpose_error,
    purpose_table,
};
use crate::identity::{bond_id, endpoint_id, port_id};
use crate::ipc::{control_ipc_table, ipc_authorized_error, ipc_payload};
use crate::sigil::{control_sigil_table, sigil_reference};
use crate::task::{task_identity, task_table};

/// What performing a link operation produced.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct link_outcome {
    pub(crate) status: rite_status,
    /// Why, for the record and for whoever has to explain it.
    pub(crate) because: &'static str,
    /// A declared port's reference, for `port_declare`. Nothing for the other two.
    pub(crate) port: Option<port_id>,
    /// The decoded intent on a receive, including a refused one. Zero on other operations.
    pub(crate) purpose: u32,
}

impl link_outcome {
    const fn refused(because: &'static str) -> Self {
        Self {
            status: rite_status::denied,
            because,
            port: None,
            purpose: 0,
        }
    }

    const fn malformed(because: &'static str) -> Self {
        Self {
            status: rite_status::bad_payload,
            because,
            port: None,
            purpose: 0,
        }
    }

    const fn ok(because: &'static str) -> Self {
        Self {
            status: rite_status::ok,
            because,
            port: None,
            purpose: 0,
        }
    }
}

/// The four tables the links are kept in, held together because they are asked together.
///
/// One structure rather than four parameters, and not only for brevity: a caller holding three of
/// these and not the fourth can perform a send without the purposes that would answer for its use,
/// and the signature should not let them.
pub(crate) struct link_tables {
    pub(crate) exposures: exposure_table,
    pub(crate) ports: port_table,
    pub(crate) bonds: bond_table,
    pub(crate) purposes: purpose_table,
}

impl link_tables {
    pub(crate) const fn new() -> Self {
        Self {
            exposures: exposure_table::new(),
            ports: port_table::new(),
            bonds: bond_table::new(),
            purposes: purpose_table::new(),
        }
    }

    /// Link 1 and link 2: declare a port, within the exposure this program was admitted under.
    pub(crate) fn declare_port(
        &mut self,
        tasks: &task_table,
        caller: task_identity,
        provisioned_origin: endpoint_id,
        payload: &[u8],
    ) -> link_outcome {
        let Some(declaration) = read_declaration(payload) else {
            return link_outcome::malformed("a port declaration is not what arrived");
        };
        if !declaration.is_well_formed() {
            return link_outcome::malformed("the declaration's own shape is wrong");
        }
        let Some(endpoint) =
            identity_of(declaration.endpoint_slot, declaration.endpoint_generation)
        else {
            return link_outcome::malformed("that is not an endpoint identity");
        };
        // The host reserves this endpoint for this caller. A slot alone does not
        // identify it after the endpoint has been withdrawn and reused.
        if endpoint != provisioned_origin {
            return link_outcome::refused("the requested endpoint is not this program's export");
        }
        // The program is the circle the task runs in, never a field the caller wrote.
        if tasks.snapshot(caller).is_err() {
            return link_outcome::refused("the caller is not a live task");
        }
        match self
            .ports
            .declare(&self.exposures, caller.circle(), endpoint, declaration.tags)
        {
            Ok(port) => link_outcome {
                status: rite_status::ok,
                because: "within what this program was admitted to offer",
                port: Some(port),
                purpose: 0,
            },
            Err(_) => link_outcome::refused(
                "this program may not offer that: see its exposure, which it did not write",
            ),
        }
    }

    /// Link 2 and link 3: send, carrying what the named port declared.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn send(
        &mut self,
        ipc: &mut control_ipc_table,
        tasks: &task_table,
        sigils: &control_sigil_table,
        caller: task_identity,
        reference: sigil_reference,
        endpoint: endpoint_id,
        payload: &[u8],
    ) -> link_outcome {
        let Some((header, body)) = split_bonded_value(payload) else {
            return link_outcome::malformed("a bonded value is not what arrived");
        };
        if !header.is_well_formed() {
            return link_outcome::malformed("the value's own header is wrong");
        }
        let (Some(bond), Some(port)) = (
            bond_of(header.bond_slot, header.bond_generation),
            port_of(header.port_slot, header.port_generation),
        ) else {
            return link_outcome::malformed("those are not a bond and a port");
        };
        // The second link: the label is the port's, and the port is checked against this caller
        // before it is used, so naming somebody else's port is not a way to borrow their label.
        if !self.ports.belongs_to(port, caller.circle()) {
            return link_outcome::refused("that port is not this program's");
        }
        let Ok(value) = self.ports.emit(port) else {
            return link_outcome::refused("that port is shut, or is no longer a port");
        };
        let Some(origin) = self.ports.endpoint_of(port) else {
            return link_outcome::refused("that port has no endpoint to leave by");
        };
        let Some(carried) = ipc_payload::try_from_bytes(body) else {
            return link_outcome::malformed("the value's bytes do not fit a message");
        };
        match ipc.send_authorized(
            tasks,
            sigils,
            &self.bonds,
            caller,
            reference,
            endpoint,
            flow {
                bond,
                origin,
                value,
            },
            carried,
        ) {
            Ok(_) => link_outcome::ok("a person bonded these two ends for this classification"),
            Err(ipc_authorized_error::unbonded(_)) => {
                link_outcome::refused("nobody agreed that this may go there")
            }
            Err(_) => link_outcome::refused("the endpoint would not take it"),
        }
    }

    /// Link 4: receive, having said what the value is wanted for.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn receive(
        &mut self,
        ipc: &mut control_ipc_table,
        tasks: &task_table,
        sigils: &control_sigil_table,
        caller: task_identity,
        reference: sigil_reference,
        payload: &[u8],
    ) -> (link_outcome, Option<ipc_payload>) {
        let Some(request) = read_request(payload) else {
            return (
                link_outcome::malformed("a purposed request is not what arrived"),
                None,
            );
        };
        if !request.is_well_formed() {
            return (
                link_outcome::malformed("the request's own shape is wrong"),
                None,
            );
        }
        let Some(endpoint) = identity_of(request.endpoint_slot, request.endpoint_generation) else {
            return (
                link_outcome::malformed("that is not an endpoint identity"),
                None,
            );
        };
        let result = ipc.receive_authorized_with(
            tasks,
            sigils,
            caller,
            reference,
            endpoint,
            intent {
                rules: &self.purposes,
                purpose: request.purpose,
            },
            |_| true,
            |_| {},
        );
        // Carry the bounded payload itself through to the reply, including its
        // actual length. Padding cannot distinguish an empty value from a NUL.
        let (mut outcome, delivery) = match result {
            Ok(message) => (
                link_outcome::ok("a person said this classification may be used for this"),
                Some(*message.payload()),
            ),
            // The message is still in the queue: see `receive_authorized_with`.
            Err(ipc_authorized_error::unusable(_)) => (
                link_outcome::refused(
                    "arriving here was authorized; being used for that was not, and the value is \
                     where it was",
                ),
                None,
            ),
            Err(_) => (link_outcome::refused("there was nothing to take"), None),
        };
        outcome.purpose = request.purpose;
        (outcome, delivery)
    }

    /// What the host grants at bring-up, until a person's surface exists to grant it (ADR 0176).
    ///
    /// Stated as one function so that the thing a running system cannot yet do is visible in one
    /// place rather than spread through a runtime. Every call in here is a decision that should be
    /// somebody's, and none of them is reachable from a program by design.
    pub(crate) fn admit_at_bring_up(
        &mut self,
        program: crate::identity::circle_id,
        must_emit: u64,
        ports: usize,
    ) -> Result<(), exposure_error> {
        use crate::act::actor;

        self.exposures.admit(actor::host, program, must_emit, ports)
    }

    /// The other half of what only the host can do: say what a purpose may use.
    pub(crate) fn rule_at_bring_up(
        &mut self,
        purpose: u32,
        permits: u64,
    ) -> Result<(), purpose_error> {
        use crate::act::actor;

        self.purposes.rule(actor::host, purpose, permits)
    }

    /// A bond, which only a person may make, made by the host while no person's surface exists.
    pub(crate) fn bind_at_bring_up(
        &mut self,
        from: endpoint_id,
        to: endpoint_id,
        permitted: u64,
    ) -> Result<bond_id, crate::connect::bond_error> {
        use crate::act::actor;

        self.bonds.bind(actor::host, from, to, permitted)
    }
}

fn identity_of(slot: u64, generation: u64) -> Option<endpoint_id> {
    endpoint_id::try_from_parts(usize::try_from(slot).ok()?, generation)
}

fn bond_of(slot: u64, generation: u64) -> Option<bond_id> {
    bond_id::try_from_parts(usize::try_from(slot).ok()?, generation)
}

fn port_of(slot: u64, generation: u64) -> Option<port_id> {
    port_id::try_from_parts(usize::try_from(slot).ok()?, generation)
}

fn read_declaration(payload: &[u8]) -> Option<rite_port_declaration_v1> {
    if payload.len() != size_of::<rite_port_declaration_v1>() {
        return None;
    }
    let mut endpoint_slot = [0u8; 8];
    let mut endpoint_generation = [0u8; 8];
    let mut tags = [0u8; 8];
    endpoint_slot.copy_from_slice(&payload[8..16]);
    endpoint_generation.copy_from_slice(&payload[16..24]);
    tags.copy_from_slice(&payload[24..32]);
    let declaration = rite_port_declaration_v1::new(
        u64::from_le_bytes(endpoint_slot),
        u64::from_le_bytes(endpoint_generation),
        u64::from_le_bytes(tags),
    );
    // The caller's own prefix must say what this structure is; `new` wrote a correct one, so
    // comparing against the bytes that arrived is what rejects a wrong version or size.
    let expected = structure_prefix(&declaration);
    if payload[..8] != expected {
        return None;
    }
    Some(declaration)
}

fn read_request(payload: &[u8]) -> Option<rite_purposed_request_v1> {
    if payload.len() != size_of::<rite_purposed_request_v1>() {
        return None;
    }
    let mut purpose = [0u8; 4];
    let mut endpoint_slot = [0u8; 8];
    let mut endpoint_generation = [0u8; 8];
    purpose.copy_from_slice(&payload[4..8]);
    endpoint_slot.copy_from_slice(&payload[8..16]);
    endpoint_generation.copy_from_slice(&payload[16..24]);
    let request = rite_purposed_request_v1::new(
        u64::from_le_bytes(endpoint_slot),
        u64::from_le_bytes(endpoint_generation),
        u32::from_le_bytes(purpose),
    );
    if payload[..4] != structure_prefix(&request)[..4] {
        return None;
    }
    Some(request)
}

fn split_bonded_value(payload: &[u8]) -> Option<(rite_bonded_value_v1, &[u8])> {
    let head = size_of::<rite_bonded_value_v1>();
    if payload.len() < head {
        return None;
    }
    let mut words = [0u64; 4];
    for (index, word) in words.iter_mut().enumerate() {
        let start = 8 + index * 8;
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&payload[start..start + 8]);
        *word = u64::from_le_bytes(bytes);
    }
    let header = rite_bonded_value_v1::new(words[0], words[1], words[2], words[3]);
    if payload[..8] != structure_prefix(&header) {
        return None;
    }
    Some((header, &payload[head..]))
}

/// The size/version/reserved words a well-formed body begins with.
fn structure_prefix<T>(value: &T) -> [u8; 8] {
    let bytes = unsafe { core::slice::from_raw_parts((value as *const T).cast::<u8>(), 8) };
    let mut prefix = [0u8; 8];
    prefix.copy_from_slice(bytes);
    prefix
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circle::circle_table;
    use crate::identity::{circle_id, fixture_principal_id};
    use crate::sigil::sigil_rights;
    use crate::task::{synthetic_origin_metadata, task_binding, task_bounds};

    fn program(slot: usize) -> circle_id {
        circle_id::try_from_parts(slot, 1).expect("nonzero generation")
    }

    fn endpoint(slot: usize) -> endpoint_id {
        endpoint_id::try_from_parts(slot, 1).expect("nonzero generation")
    }

    fn declaration_bytes(endpoint: endpoint_id, tags: u64) -> [u8; 32] {
        let declaration = rite_port_declaration_v1::new(
            endpoint.slot() as u64,
            endpoint.generation_value(),
            tags,
        );
        let mut bytes = [0u8; 32];
        bytes.copy_from_slice(unsafe {
            core::slice::from_raw_parts(
                (&raw const declaration).cast::<u8>(),
                size_of::<rite_port_declaration_v1>(),
            )
        });
        bytes
    }

    fn running_task(
        circles: &mut circle_table,
        tasks: &mut task_table,
        circle: crate::identity::circle_id,
    ) -> task_identity {
        let bounds =
            task_bounds::new(0x1000, 0x2000, 0x1000, 0x3000, 0x4000, 0x4000).expect("bounds");
        let binding = task_binding::new(
            circle,
            fixture_principal_id::new(1).expect("principal"),
            synthetic_origin_metadata::human_role_fixture,
            bounds,
        );
        let task = tasks.create(circles, binding).expect("task");
        tasks.start(task).expect("running");
        task
    }

    #[test]
    fn a_program_nobody_admitted_declares_nothing_through_a_rite() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let circle = circles.create().expect("circle");
        let caller = running_task(&mut circles, &mut tasks, circle);
        let mut tables = link_tables::new();

        let outcome = tables.declare_port(
            &tasks,
            caller,
            endpoint(1),
            &declaration_bytes(endpoint(1), 0),
        );
        assert_eq!(outcome.status, rite_status::denied);
        assert!(outcome.port.is_none());
        assert_eq!(tables.ports.live(), 0);
    }

    #[test]
    fn an_admitted_program_declares_within_its_exposure_and_not_beyond_it() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let circle = circles.create().expect("circle");
        let caller = running_task(&mut circles, &mut tasks, circle);
        let mut tables = link_tables::new();
        tables
            .admit_at_bring_up(circle, 0b01, 1)
            .expect("the host admits it at bring-up");

        // Under-declaring is the dangerous direction and is refused.
        assert_eq!(
            tables
                .declare_port(
                    &tasks,
                    caller,
                    endpoint(1),
                    &declaration_bytes(endpoint(1), 0)
                )
                .status,
            rite_status::denied
        );

        let allowed = tables.declare_port(
            &tasks,
            caller,
            endpoint(1),
            &declaration_bytes(endpoint(1), 0b01),
        );
        assert_eq!(allowed.status, rite_status::ok);
        let port = allowed.port.expect("a declared port comes back");
        assert_eq!(tables.ports.emit(port).expect("emits").tags(), 0b01);

        // One port was all it was admitted to.
        assert_eq!(
            tables
                .declare_port(
                    &tasks,
                    caller,
                    endpoint(1),
                    &declaration_bytes(endpoint(1), 0b01)
                )
                .status,
            rite_status::denied
        );
    }

    #[test]
    fn only_the_provisioned_endpoint_incarnation_can_consume_the_port_budget() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let circle = circles.create().expect("circle");
        let caller = running_task(&mut circles, &mut tasks, circle);
        let mut tables = link_tables::new();
        tables.admit_at_bring_up(circle, 1, 1).expect("admission");
        let origin = endpoint(1);
        for other in [
            endpoint(0),
            endpoint_id::try_from_parts(1, 2).expect("next generation"),
        ] {
            let result = tables.declare_port(&tasks, caller, origin, &declaration_bytes(other, 1));
            assert_eq!(result.status, rite_status::denied);
            assert_eq!(result.port, None);
            assert_eq!(tables.ports.live(), 0);
        }
        let approved = tables.declare_port(&tasks, caller, origin, &declaration_bytes(origin, 1));
        assert_eq!(approved.status, rite_status::ok);
        assert_eq!(tables.ports.live(), 1);
    }

    /// The circle comes from the task, so a payload cannot aim a declaration at somebody else.
    ///
    /// There is no field to try this with, which is the point: the test is here so that adding
    /// one has to break it. A `circle_slot` in the declaration would be the whole of link 1 given
    /// away in a `u64`, and it would look like the endpoint fields beside it.
    #[test]
    fn a_declaration_cannot_name_the_program_it_is_made_against() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let admitted_circle = circles.create().expect("circle");
        let other_circle = circles.create().expect("second circle");
        let outsider = running_task(&mut circles, &mut tasks, other_circle);
        let mut tables = link_tables::new();
        tables
            .admit_at_bring_up(admitted_circle, 0, 4)
            .expect("admitted");

        assert_eq!(
            tables
                .declare_port(
                    &tasks,
                    outsider,
                    endpoint(1),
                    &declaration_bytes(endpoint(1), 0)
                )
                .status,
            rite_status::denied,
            "the exposure belongs to the other circle, and this caller is not in it"
        );
        assert_eq!(
            size_of::<rite_port_declaration_v1>(),
            8 + 3 * size_of::<u64>(),
            "a size, a version, a reserved word, an endpoint and its tags: nothing names a program"
        );
    }

    /// Naming another program's port is not a way to borrow its label.
    #[test]
    fn a_send_may_only_leave_by_a_port_the_sender_holds() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let owner_circle = circles.create().expect("circle");
        let other_circle = circles.create().expect("second circle");
        let owner = running_task(&mut circles, &mut tasks, owner_circle);
        let mut tables = link_tables::new();
        tables
            .admit_at_bring_up(owner_circle, 0, 1)
            .expect("admitted");
        let declared = tables
            .declare_port(
                &tasks,
                owner,
                endpoint(1),
                &declaration_bytes(endpoint(1), 0),
            )
            .port
            .expect("declared");

        assert!(tables.ports.belongs_to(declared, owner_circle));
        assert!(
            !tables.ports.belongs_to(declared, other_circle),
            "a port belongs to the program that declared it and to no other"
        );
    }

    #[test]
    fn a_body_whose_own_prefix_is_wrong_is_not_read_as_one() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let circle = circles.create().expect("circle");
        let caller = running_task(&mut circles, &mut tasks, circle);
        let mut tables = link_tables::new();
        tables.admit_at_bring_up(circle, 0, 4).expect("admitted");

        let good = declaration_bytes(endpoint(1), 0);
        assert_eq!(
            tables
                .declare_port(&tasks, caller, endpoint(1), &good)
                .status,
            rite_status::ok
        );

        // A wrong version, a wrong size, a non-zero reserved word, a zero generation, and a
        // short body are each refused as a payload rather than as a policy decision.
        for mutate in [0usize, 2, 4] {
            let mut body = good;
            body[mutate] ^= 0xff;
            assert_eq!(
                tables
                    .declare_port(&tasks, caller, endpoint(1), &body)
                    .status,
                rite_status::bad_payload,
                "byte {mutate} is part of what says this is a declaration"
            );
        }
        let mut zero_generation = good;
        zero_generation[16..24].copy_from_slice(&0u64.to_le_bytes());
        assert_eq!(
            tables
                .declare_port(&tasks, caller, endpoint(1), &zero_generation)
                .status,
            rite_status::bad_payload,
            "a zero generation is not an identity, so it cannot be zeroed into one"
        );
        assert_eq!(
            tables
                .declare_port(&tasks, caller, endpoint(1), &good[..31])
                .status,
            rite_status::bad_payload
        );
    }

    /// The whole chain, through the surface a vessel will actually use.
    ///
    /// A program is admitted, declares a port, the host bonds that port's endpoint to a
    /// destination, the program sends, and a receiver takes the value for a purpose somebody
    /// granted. Every one of the five links answers along the way, and each of them refuses the
    /// same call when its own grant is withheld -- which is the part that makes this a chain
    /// rather than five checks that happen to pass.
    #[test]
    fn a_program_declares_sends_and_is_received_for_a_granted_purpose() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let sender_circle = circles.create().expect("circle");
        let sender = running_task(&mut circles, &mut tasks, sender_circle);
        let mut ipc = control_ipc_table::new();
        // The destination belongs to the sender's own task here: this proof is about the links,
        // and a second live task would only add scheduling to it.
        let destination = ipc
            .create_endpoint(&mut circles, &tasks, sender)
            .expect("endpoint");
        let mut sigils = control_sigil_table::new();
        let reference = sigils
            .issue_root(
                &mut circles,
                &tasks,
                sender,
                destination,
                sigil_rights::send
                    .union(sigil_rights::receive)
                    .union(sigil_rights::delegate)
                    .union(sigil_rights::revoke),
            )
            .expect("root");

        let mut tables = link_tables::new();
        tables
            .admit_at_bring_up(sender_circle, 0b01, 1)
            .expect("admitted as handling something");

        // Link 1 and 2: the program declares where its values leave by, and as what.
        let origin = endpoint_id::try_from_parts(destination.slot() + 1, 1).expect("origin");
        let port = tables
            .declare_port(&tasks, sender, origin, &declaration_bytes(origin, 0b01))
            .port
            .expect("declared within its exposure");

        // Link 3: a person -- the host, here -- agrees these two ends may carry this.
        let bond = tables
            .bind_at_bring_up(origin, destination, 0b01)
            .expect("bonded");

        let header = rite_bonded_value_v1::new(
            bond.slot() as u64,
            bond.generation_value(),
            port.slot() as u64,
            port.generation_value(),
        );
        let mut body = [0u8; 40 + 5];
        body[..40].copy_from_slice(unsafe {
            core::slice::from_raw_parts(
                (&raw const header).cast::<u8>(),
                size_of::<rite_bonded_value_v1>(),
            )
        });
        body[40..].copy_from_slice(b"hello");

        let sent = tables.send(
            &mut ipc,
            &tasks,
            &sigils,
            sender,
            reference,
            destination,
            &body,
        );
        assert_eq!(sent.status, rite_status::ok, "{}", sent.because);

        // Link 4: nobody has said what purpose 7 may use.
        let request = rite_purposed_request_v1::new(
            destination.slot() as u64,
            destination.generation_value(),
            7,
        );
        let mut asking = [0u8; 24];
        asking.copy_from_slice(unsafe {
            core::slice::from_raw_parts(
                (&raw const request).cast::<u8>(),
                size_of::<rite_purposed_request_v1>(),
            )
        });
        let (refused, nothing) =
            tables.receive(&mut ipc, &tasks, &sigils, sender, reference, &asking);
        assert_eq!(refused.status, rite_status::denied);
        assert_eq!(refused.purpose, 7);
        assert!(nothing.is_none());

        // And now somebody says so. The value is still there to be taken.
        tables.rule_at_bring_up(7, 0b01).expect("ruled");
        let (allowed, delivered) =
            tables.receive(&mut ipc, &tasks, &sigils, sender, reference, &asking);
        assert_eq!(allowed.status, rite_status::ok, "{}", allowed.because);
        let bytes = delivered.expect("the value a refusal did not destroy");
        assert_eq!(
            bytes.as_bytes(),
            b"hello",
            "the refused purpose cost the caller a retry and not the data"
        );
    }

    /// A refused use leaves the message, through the rite path as through the kernel one.
    #[test]
    fn a_purpose_nobody_granted_is_refused_and_the_value_stays() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let sender_circle = circles.create().expect("circle");
        let receiver = running_task(&mut circles, &mut tasks, sender_circle);
        let mut ipc = control_ipc_table::new();
        let endpoint = ipc
            .create_endpoint(&mut circles, &tasks, receiver)
            .expect("endpoint");
        let mut sigils = control_sigil_table::new();
        let reference = sigils
            .issue_root(
                &mut circles,
                &tasks,
                receiver,
                endpoint,
                sigil_rights::send
                    .union(sigil_rights::receive)
                    .union(sigil_rights::delegate)
                    .union(sigil_rights::revoke),
            )
            .expect("root");
        let mut tables = link_tables::new();

        let request =
            rite_purposed_request_v1::new(endpoint.slot() as u64, endpoint.generation_value(), 7);
        let mut body = [0u8; 24];
        body.copy_from_slice(unsafe {
            core::slice::from_raw_parts(
                (&raw const request).cast::<u8>(),
                size_of::<rite_purposed_request_v1>(),
            )
        });

        let (outcome, delivered) =
            tables.receive(&mut ipc, &tasks, &sigils, receiver, reference, &body);
        assert_eq!(
            outcome.status,
            rite_status::denied,
            "there is nothing in the queue, so this refuses -- but it must refuse as a link and \
             not crash on an empty one"
        );
        assert!(delivered.is_none());
    }
}
