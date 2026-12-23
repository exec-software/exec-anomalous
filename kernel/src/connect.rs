#![cfg_attr(not(test), allow(dead_code))]

//! The third link: may this flow from here to there?
//!
//! [ADR 0175](../../docs/adr/0175-enforce-authority-at-every-link-of-a-transaction.md) and
//! [transaction-authority](../../specs/system/transaction-authority.md) describe five links at
//! which a transaction is authorized. This is the one with no precedent in a process-boundary
//! system, and the one the whole design exists for.
//!
//! The reason it cannot be delegated to either side: **neither vendor knows about the other, so
//! neither can have agreed.** The program producing a value never heard of the program about to
//! receive it. Asking the sender whether it trusts the receiver is asking a question it has no
//! standing to answer, and asking the receiver whether it trusts the sender is the same question
//! with the same problem. A person agreed, once, to a specific flow — and this is where that
//! agreement is written down in a form the kernel can enforce afterwards.
//!
//! ## What a bond is
//!
//! A kernel-owned record that a value carrying *these* classifications may cross from *this*
//! endpoint to *that* one. Not "these two programs may talk": the authorization names what may
//! cross, because "connected" and "may carry anything" are different permissions and conflating
//! them is how a reasonable connection becomes an exfiltration path.
//!
//! Default-deny. A bond permits nothing it was not asked to permit, and two endpoints with no
//! bond between them carry nothing at all.
//!
//! ## Why tags are opaque here
//!
//! A classification is host-assigned and host-interpreted. The kernel stores a bitset and has no
//! idea what any bit means, which is deliberate: ADR 0175 keeps policy above the kernel, and a
//! kernel that knew `personal` from `telemetry` would be holding policy. Sixty-four opaque bits,
//! meaning assigned above, enforcement below.
//!
//! ## Why the label travels with the value
//!
//! A classification is a property of the thing, not of the place it was sitting. Filing systems
//! launder classification: a copy out of a protected directory is an unprotected file, and every
//! system that has tried to fix that with inherited directory permissions has lost to the first
//! program that writes a temporary file. So the value carries its own tags and its own origin,
//! and both survive being moved, converted and passed on.
//!
//! ## Making a bond needs somebody watching
//!
//! Establishing a new flow between two vendors is not an arrangement change; it is the creation
//! of a path that did not exist, and it cannot be undone by noticing afterwards once something
//! has crossed. So [`bond_table::bind`] refuses an unattended actor, which is the fifth link's
//! rule applied to the third link's act rather than a second policy invented here.

use crate::act::actor;
use crate::identity::{bond_id, endpoint_id, next_generation};

/// How many live bonds the kernel holds. Fixed, like every other kernel table.
pub(crate) const bond_capacity: usize = 8;

/// What a value is, travelling with the value.
///
/// `tags` is an opaque host-assigned bitset; the kernel never interprets a bit. `origin` is the
/// endpoint it came from, so a chain can be reconstructed after the fact — which is the question
/// asked after an incident and cannot be answered retrospectively if nobody recorded it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct label {
    pub(crate) tags: u64,
    pub(crate) origin: endpoint_id,
}

impl label {
    /// A value carrying no classification. Still subject to its bond: "unclassified" is a
    /// statement about the value, not a permission to go anywhere.
    pub(crate) const fn plain(origin: endpoint_id) -> Self {
        Self { tags: 0, origin }
    }

    pub(crate) const fn tagged(origin: endpoint_id, tags: u64) -> Self {
        Self { tags, origin }
    }
}

/// One value crossing, and the agreement it crosses under.
///
/// Grouped because they are one fact, not three: *this* value, from *this* origin, under *this*
/// person's agreement. Passing them separately invites a caller to supply a bond that has
/// nothing to do with the value beside it, which is the mistake the type exists to prevent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct flow {
    pub(crate) bond: bond_id,
    pub(crate) origin: endpoint_id,
    pub(crate) value: label,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum bond_error {
    /// Every slot is live. Bonds are a fixed resource like every other kernel table.
    no_capacity,
    /// Generations are exhausted for that slot, so a reference could be ambiguous.
    generation_exhausted,
    /// Nobody was watching, and a new path between two vendors is not an unattended act.
    unattended,
    /// The reference names no live bond, or names one from a previous generation.
    no_such_bond,
    /// A bond between an endpoint and itself is not a flow between two parties.
    same_endpoint,
}

/// Why a value was or was not carried.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct carriage {
    pub(crate) allowed: bool,
    pub(crate) because: &'static str,
    pub(crate) remedy: Option<&'static str>,
}

#[derive(Clone, Copy)]
struct bond_slot {
    active: bool,
    generation: u64,
    from_slot: usize,
    from_generation: u64,
    to_slot: usize,
    to_generation: u64,
    permitted: u64,
}

impl bond_slot {
    const fn empty() -> Self {
        Self {
            active: false,
            generation: 0,
            from_slot: 0,
            from_generation: 0,
            to_slot: 0,
            to_generation: 0,
            permitted: 0,
        }
    }

    fn matches(&self, from: endpoint_id, to: endpoint_id) -> bool {
        self.from_slot == from.slot()
            && self.from_generation == from.generation_value()
            && self.to_slot == to.slot()
            && self.to_generation == to.generation_value()
    }
}

/// Every flow this machine has been told to allow.
pub(crate) struct bond_table {
    slots: [bond_slot; bond_capacity],
}

impl bond_table {
    pub(crate) const fn new() -> Self {
        Self {
            slots: [bond_slot::empty(); bond_capacity],
        }
    }

    /// Record that a person agreed to a specific flow.
    ///
    /// `permitted` is the exact set of classifications that may cross. Passing zero makes a bond
    /// that carries only unclassified values, which is a useful and deliberate thing to ask for
    /// rather than a mistake.
    pub(crate) fn bind(
        &mut self,
        by: actor,
        from: endpoint_id,
        to: endpoint_id,
        permitted: u64,
    ) -> Result<bond_id, bond_error> {
        if !by.is_attended() {
            return Err(bond_error::unattended);
        }
        if from.slot() == to.slot() && from.generation_value() == to.generation_value() {
            return Err(bond_error::same_endpoint);
        }
        let slot = self
            .slots
            .iter()
            .position(|held| !held.active)
            .ok_or(bond_error::no_capacity)?;
        let generation =
            next_generation(self.slots[slot].generation).ok_or(bond_error::generation_exhausted)?;
        self.slots[slot] = bond_slot {
            active: true,
            generation: generation.get(),
            from_slot: from.slot(),
            from_generation: from.generation_value(),
            to_slot: to.slot(),
            to_generation: to.generation_value(),
            permitted,
        };
        Ok(bond_id::from_parts(slot, generation))
    }

    /// Withdraw a flow. The next value refused, not the one already across.
    ///
    /// Said plainly because it is the limit of what revocation can mean here: this stops further
    /// carriage and does nothing about what has already arrived. A revocation that claimed to
    /// recall delivered values would be claiming something no kernel can do.
    pub(crate) fn revoke(&mut self, bond: bond_id) -> Result<(), bond_error> {
        let slot = self.live_slot(bond)?;
        self.slots[slot].active = false;
        Ok(())
    }

    /// The third link, asked.
    ///
    /// Re-asked on every carriage rather than only when the bond is made, because a bond is a
    /// standing permission and the value crossing it is different every time. A check performed
    /// once, at the moment two things were connected, authorizes everything that follows
    /// forever — which is the admission-time check this whole design exists to replace.
    pub(crate) fn may_carry(&self, crossing: flow, to: endpoint_id) -> carriage {
        let flow {
            bond,
            origin: from,
            value,
        } = crossing;
        let Ok(slot) = self.live_slot(bond) else {
            return carriage {
                allowed: false,
                because: "no live bond says these two may carry anything",
                remedy: Some("have a person bond the two endpoints, naming what may cross"),
            };
        };
        let held = &self.slots[slot];
        if !held.matches(from, to) {
            return carriage {
                allowed: false,
                because: "that bond is between a different pair of endpoints",
                remedy: Some("use the bond made for this pair, or have a person make one"),
            };
        }
        if value.tags & !held.permitted != 0 {
            return carriage {
                allowed: false,
                because: "this value carries a classification the bond was not given",
                remedy: Some("have a person widen the bond, if that is what they meant"),
            };
        }
        carriage {
            allowed: true,
            because: "a person bonded these two for exactly what this value carries",
            remedy: None,
        }
    }

    /// What a bond permits, for a reader. `None` when it names no live bond.
    pub(crate) fn permits(&self, bond: bond_id) -> Option<u64> {
        self.live_slot(bond)
            .ok()
            .map(|slot| self.slots[slot].permitted)
    }

    pub(crate) fn live(&self) -> usize {
        self.slots.iter().filter(|held| held.active).count()
    }

    fn live_slot(&self, bond: bond_id) -> Result<usize, bond_error> {
        let slot = bond.slot();
        let held = self.slots.get(slot).ok_or(bond_error::no_such_bond)?;
        if !held.active || held.generation != bond.generation_value() {
            return Err(bond_error::no_such_bond);
        }
        Ok(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(slot: usize, generation: u64) -> endpoint_id {
        endpoint_id::try_from_parts(slot, generation).expect("nonzero generation")
    }

    fn watched() -> actor {
        actor::agent { attended: true }
    }

    #[test]
    fn two_endpoints_with_no_bond_carry_nothing() {
        let bonds = bond_table::new();
        let from = endpoint(0, 1);
        let to = endpoint(1, 1);
        // A reference that was never issued.
        let absent = bond_id::try_from_parts(0, 1).expect("nonzero");
        let answer = bonds.may_carry(
            flow {
                bond: absent,
                origin: from,
                value: label::plain(from),
            },
            to,
        );
        assert!(
            !answer.allowed,
            "default-deny is the whole posture: connected and may-carry-anything are different \
             permissions"
        );
        assert!(answer.remedy.is_some());
    }

    #[test]
    fn a_bond_carries_exactly_what_it_was_given_and_no_more() {
        let mut bonds = bond_table::new();
        let from = endpoint(0, 1);
        let to = endpoint(1, 1);
        let bond = bonds.bind(watched(), from, to, 0b0101).expect("bound");

        for tags in [0b0000u64, 0b0001, 0b0100, 0b0101] {
            assert!(
                bonds
                    .may_carry(
                        flow {
                            bond,
                            origin: from,
                            value: label::tagged(from, tags)
                        },
                        to
                    )
                    .allowed,
                "tags {tags:#b} are within what the bond was given"
            );
        }
        for tags in [0b0010u64, 0b1000, 0b0111, u64::MAX] {
            let answer = bonds.may_carry(
                flow {
                    bond,
                    origin: from,
                    value: label::tagged(from, tags),
                },
                to,
            );
            assert!(!answer.allowed, "tags {tags:#b} were never permitted");
            assert!(answer.remedy.is_some());
        }
    }

    #[test]
    fn a_bond_is_for_one_pair_and_cannot_be_used_for_another() {
        let mut bonds = bond_table::new();
        let from = endpoint(0, 1);
        let to = endpoint(1, 1);
        let elsewhere = endpoint(2, 1);
        let bond = bonds.bind(watched(), from, to, u64::MAX).expect("bound");

        assert!(
            bonds
                .may_carry(
                    flow {
                        bond,
                        origin: from,
                        value: label::plain(from)
                    },
                    to
                )
                .allowed
        );
        assert!(
            !bonds
                .may_carry(
                    flow {
                        bond,
                        origin: from,
                        value: label::plain(from)
                    },
                    elsewhere
                )
                .allowed,
            "a bond that could be redirected is not an agreement about a specific flow"
        );
        assert!(
            !bonds
                .may_carry(
                    flow {
                        bond,
                        origin: elsewhere,
                        value: label::plain(elsewhere)
                    },
                    to
                )
                .allowed
        );
        assert!(
            !bonds
                .may_carry(
                    flow {
                        bond,
                        origin: to,
                        value: label::plain(to)
                    },
                    from
                )
                .allowed,
            "a bond is directional; agreeing that A may send to B is not agreeing to the reverse"
        );
    }

    #[test]
    fn making_a_flow_between_two_vendors_needs_somebody_watching() {
        let mut bonds = bond_table::new();
        let from = endpoint(0, 1);
        let to = endpoint(1, 1);
        assert_eq!(
            bonds.bind(actor::agent { attended: false }, from, to, 0),
            Err(bond_error::unattended),
            "a path that did not exist before cannot be undone by noticing afterwards"
        );
        assert_eq!(bonds.live(), 0);
        for who in [actor::person, actor::agent { attended: true }, actor::host] {
            assert!(bonds.bind(who, from, to, 0).is_ok(), "{who:?} is attended");
        }
    }

    #[test]
    fn a_revoked_bond_refuses_the_next_value() {
        let mut bonds = bond_table::new();
        let from = endpoint(0, 1);
        let to = endpoint(1, 1);
        let bond = bonds.bind(watched(), from, to, u64::MAX).expect("bound");
        assert!(
            bonds
                .may_carry(
                    flow {
                        bond,
                        origin: from,
                        value: label::plain(from)
                    },
                    to
                )
                .allowed
        );

        bonds.revoke(bond).expect("revoked");
        assert!(
            !bonds
                .may_carry(
                    flow {
                        bond,
                        origin: from,
                        value: label::plain(from)
                    },
                    to
                )
                .allowed,
            "revocation has to take effect on the next carriage or it is advice"
        );
        assert_eq!(bonds.revoke(bond), Err(bond_error::no_such_bond));
        assert_eq!(bonds.permits(bond), None);
    }

    #[test]
    fn a_reused_slot_does_not_answer_for_the_bond_that_held_it() {
        let mut bonds = bond_table::new();
        let from = endpoint(0, 1);
        let to = endpoint(1, 1);
        let first = bonds.bind(watched(), from, to, u64::MAX).expect("bound");
        bonds.revoke(first).expect("revoked");
        let second = bonds.bind(watched(), from, to, 0).expect("rebound");

        assert_eq!(
            first.slot(),
            second.slot(),
            "the slot is meant to be reused"
        );
        assert!(
            !bonds
                .may_carry(
                    flow {
                        bond: first,
                        origin: from,
                        value: label::plain(from)
                    },
                    to
                )
                .allowed,
            "a stale reference must not inherit the permission of whatever took its slot"
        );
        assert!(
            bonds
                .may_carry(
                    flow {
                        bond: second,
                        origin: from,
                        value: label::plain(from)
                    },
                    to
                )
                .allowed
        );
    }

    #[test]
    fn an_endpoint_cannot_be_bonded_to_itself() {
        let mut bonds = bond_table::new();
        let one = endpoint(3, 7);
        assert_eq!(
            bonds.bind(watched(), one, one, 0),
            Err(bond_error::same_endpoint),
            "a flow between two parties needs two parties"
        );
    }

    #[test]
    fn an_endpoint_whose_generation_moved_on_is_a_different_endpoint() {
        let mut bonds = bond_table::new();
        let from = endpoint(0, 1);
        let to = endpoint(1, 1);
        let bond = bonds.bind(watched(), from, to, u64::MAX).expect("bound");
        let reborn = endpoint(1, 2);
        assert!(
            !bonds
                .may_carry(
                    flow {
                        bond,
                        origin: from,
                        value: label::plain(from)
                    },
                    reborn
                )
                .allowed,
            "the slot is the same and the incarnation is not; a bond made to the dead one must \
             not carry to its successor"
        );
    }

    #[test]
    fn bonds_are_a_fixed_resource_and_say_so_when_spent() {
        let mut bonds = bond_table::new();
        let to = endpoint(bond_capacity + 1, 1);
        for slot in 0..bond_capacity {
            bonds
                .bind(watched(), endpoint(slot, 1), to, 0)
                .unwrap_or_else(|_| panic!("bond {slot} within capacity"));
        }
        assert_eq!(bonds.live(), bond_capacity);
        assert_eq!(
            bonds.bind(watched(), endpoint(99, 1), to, 0),
            Err(bond_error::no_capacity)
        );
    }
}
