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
use crate::identity::{bond_id, circle_id, endpoint_id, next_generation, port_id};

/// How many live bonds the kernel holds. Fixed, like every other kernel table.
pub(crate) const bond_capacity: usize = 8;

/// What a value is, travelling with the value.
///
/// `tags` is an opaque host-assigned bitset; the kernel never interprets a bit. `origin` is the
/// endpoint it came from, so a chain can be reconstructed after the fact — which is the question
/// asked after an incident and cannot be answered retrospectively if nobody recorded it.
/// ## Nobody outside this module can make one
///
/// The fields are private and there is no public constructor, which is the whole difference
/// between a classification and a claim. If the sender could build its own label it would be
/// asserting what its value is, and link 3 would be enforcing the sender's opinion of itself —
/// an access check that asks the applicant to fill in their own clearance.
///
/// A label is produced by [`port_table::emit`], from what the port *declares* it emits. The
/// program says what leaves through its ports once, where a person can read it; it does not get
/// to say something different per value, later, when it is the one asking to send.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct label {
    tags: u64,
    origin: Option<endpoint_id>,
}

impl label {
    pub(crate) const fn tags(self) -> u64 {
        self.tags
    }

    /// The absence of a label, for a cleared queue slot.
    ///
    /// Not a label anybody can use, and not one a port can produce. It exists so a value's label
    /// can be *stored* and *cleared* without ever being taken apart -- which is what keeps the
    /// second link honest once values start crossing. A `from_parts` that rebuilt a label out of
    /// flat fields would hand every caller in the kernel the forgery that field privacy exists to
    /// prevent, and it would look like plumbing rather than a hole.
    pub(crate) const fn void() -> Self {
        Self {
            tags: 0,
            origin: None,
        }
    }

    pub(crate) const fn is_void(&self) -> bool {
        self.origin.is_none() && self.tags == 0
    }

    /// Where the value left from, or `None` for the absence of a label.
    pub(crate) const fn origin(self) -> Option<endpoint_id> {
        self.origin
    }

    /// Module-private, and deliberately. See the type's note: the only way to a label from
    /// outside is through a port that declared what it emits.
    const fn new(origin: endpoint_id, tags: u64) -> Self {
        Self {
            tags,
            origin: Some(origin),
        }
    }
}

/// What a receiver says it wants a value for, and the rules that answer it.
///
/// One argument rather than two, because the purpose is meaningless without the rules that
/// interpret it: a caller holding a purpose and no table has nothing, and a signature that lets
/// them pass one without the other invites exactly that.
#[derive(Clone, Copy)]
pub(crate) struct intent<'rules> {
    pub(crate) rules: &'rules purpose_table,
    pub(crate) purpose: u32,
}

impl intent<'_> {
    /// The fourth link, asked.
    pub(crate) fn may_use(&self, value: label) -> carriage {
        self.rules.may_use(value, self.purpose)
    }
}

/// How many purposes the kernel holds a rule for.
pub(crate) const purpose_capacity: usize = 8;

#[derive(Clone, Copy)]
struct purpose_slot {
    active: bool,
    purpose: u32,
    permits: u64,
}

impl purpose_slot {
    const fn empty() -> Self {
        Self {
            active: false,
            purpose: 0,
            permits: 0,
        }
    }
}

/// The fourth link: does the value itself permit this, wherever it has got to?
///
/// The other four govern **movement** — what a program may offer, what may leave it, what may
/// cross to whom, and whether now is a moment anybody could stop. This one governs **use**, and
/// it is asked at the far end, after everything else has already said yes.
///
/// That is not redundancy. Arriving somewhere legitimately is not the same as being usable for
/// anything the receiver happens to want. A diagnostic bundle a person agreed to send to a
/// support tool may be read by that tool and not fed to a model; the bond authorized the
/// journey, and the journey is not the purpose.
///
/// ## It belongs to the value, not to the receiver
///
/// The receiver names what it intends. The answer comes from the classification the value has
/// been carrying since it left its port, so a value that has crossed three programs is still
/// answerable for what it is. This is where "the label travels with the value" stops being an
/// implementation detail: without it, the far end of a chain knows only who handed it something.
///
/// ## An unclassified value restricts nothing
///
/// Default-deny is the right posture for movement and the wrong one here, and the difference is
/// worth being exact about. Links 1 to 3 ask whether somebody permitted this; silence means
/// nobody did. This link asks what the *value* permits; a value carrying no classification
/// carries no restriction, and refusing it would be inventing a restriction nobody expressed.
///
/// A classified value is the other way round: it may be used only for purposes a rule names.
pub(crate) struct purpose_table {
    slots: [purpose_slot; purpose_capacity],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum purpose_error {
    no_capacity,
    unattended,
    already_ruled,
    no_such_purpose,
}

impl purpose_table {
    pub(crate) const fn new() -> Self {
        Self {
            slots: [purpose_slot::empty(); purpose_capacity],
        }
    }

    /// Record which classifications may be used for a purpose.
    ///
    /// Attended, like every other decision about what may happen to somebody's data. Deciding
    /// that personal information may be used for training is exactly the kind of permission that
    /// should not be granted by a program at three in the morning.
    pub(crate) fn rule(
        &mut self,
        by: actor,
        purpose: u32,
        permits: u64,
    ) -> Result<(), purpose_error> {
        if !by.is_attended() {
            return Err(purpose_error::unattended);
        }
        if self
            .slots
            .iter()
            .any(|held| held.active && held.purpose == purpose)
        {
            return Err(purpose_error::already_ruled);
        }
        let slot = self
            .slots
            .iter()
            .position(|held| !held.active)
            .ok_or(purpose_error::no_capacity)?;
        self.slots[slot] = purpose_slot {
            active: true,
            purpose,
            permits,
        };
        Ok(())
    }

    pub(crate) fn withdraw(&mut self, purpose: u32) -> Result<(), purpose_error> {
        let slot = self
            .slots
            .iter()
            .position(|held| held.active && held.purpose == purpose)
            .ok_or(purpose_error::no_such_purpose)?;
        self.slots[slot].active = false;
        Ok(())
    }

    /// The fourth link, asked.
    pub(crate) fn may_use(&self, value: label, purpose: u32) -> carriage {
        if value.tags() == 0 {
            return carriage {
                allowed: true,
                because: "this value carries no classification, so it restricts no use",
                remedy: None,
            };
        }
        let Some(held) = self
            .slots
            .iter()
            .find(|held| held.active && held.purpose == purpose)
        else {
            return carriage {
                allowed: false,
                because: "nothing says a classified value may be used for that",
                remedy: Some("have a person say which classifications that purpose may use"),
            };
        };
        if value.tags() & !held.permits != 0 {
            return carriage {
                allowed: false,
                because: "this value carries a classification that purpose was not given",
                remedy: Some("have a person widen the purpose, if that is what they meant"),
            };
        }
        carriage {
            allowed: true,
            because: "a person said this classification may be used for this purpose",
            remedy: None,
        }
    }

    pub(crate) fn ruled(&self) -> usize {
        self.slots.iter().filter(|held| held.active).count()
    }
}

/// How many admitted programs the kernel holds an exposure for.
pub(crate) const exposure_capacity: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum exposure_error {
    no_capacity,
    /// Nobody was watching. Deciding what a program may offer is not an unattended act.
    unattended,
    /// This program already has an exposure. Changing one is a readmission, not an amendment.
    already_admitted,
    /// Nothing admitted this program to offer anything.
    not_admitted,
    /// It was admitted to export nothing, or has declared as many ports as it may.
    no_ports_allowed,
    /// The declaration carries less than the program was admitted as handling.
    under_declared,
}

#[derive(Clone, Copy)]
struct exposure_slot {
    active: bool,
    circle_slot: usize,
    circle_generation: u64,
    must_emit: u64,
    ports: usize,
}

impl exposure_slot {
    const fn empty() -> Self {
        Self {
            active: false,
            circle_slot: 0,
            circle_generation: 0,
            must_emit: 0,
            ports: 0,
        }
    }

    fn is(&self, circle: circle_id) -> bool {
        self.active
            && self.circle_slot == circle.slot()
            && self.circle_generation == circle.generation_value()
    }
}

/// The first link: may this program offer this at all?
///
/// Asked when a program is admitted, and re-asked every time it declares a port — because a
/// declaration made later is still the program saying what it offers, and a check that happened
/// only at install time would be the admission-time check this design exists to replace.
///
/// ## The question is a floor, not a ceiling
///
/// The dangerous direction is **under**-declaration. A program that tags everything `personal`
/// is being conservative and costs somebody an unnecessary consent; a program that handles
/// personal data and declares its ports unclassified has quietly removed the classification from
/// every value it touches, and links 2 and 3 will then do exactly what they are told.
///
/// So an exposure records the minimum: whoever admitted this program said it handles *these*
/// things, and no port of it may declare less. A program cannot launder a classification by
/// forgetting to mention it.
///
/// ## Why this cannot live in the program image
///
/// The program would be stating its own floor, which is the problem link 2 already solved once
/// for values. An image may *propose* what it handles; what it is admitted as handling is a
/// decision made about it, by somebody else, and kept somewhere it cannot reach.
pub(crate) struct exposure_table {
    slots: [exposure_slot; exposure_capacity],
}

impl exposure_table {
    pub(crate) const fn new() -> Self {
        Self {
            slots: [exposure_slot::empty(); exposure_capacity],
        }
    }

    /// Admit a program to offer a bounded number of ports, carrying at least `must_emit`.
    ///
    /// `ports` of zero admits a program that exports nothing at all, which is a real and common
    /// answer rather than a degenerate one: most programs should offer nothing.
    pub(crate) fn admit(
        &mut self,
        by: actor,
        circle: circle_id,
        must_emit: u64,
        ports: usize,
    ) -> Result<(), exposure_error> {
        if !by.is_attended() {
            return Err(exposure_error::unattended);
        }
        if self.slots.iter().any(|held| held.is(circle)) {
            return Err(exposure_error::already_admitted);
        }
        let slot = self
            .slots
            .iter()
            .position(|held| !held.active)
            .ok_or(exposure_error::no_capacity)?;
        self.slots[slot] = exposure_slot {
            active: true,
            circle_slot: circle.slot(),
            circle_generation: circle.generation_value(),
            must_emit,
            ports,
        };
        Ok(())
    }

    /// Withdraw a program's admission. Its live ports keep working; it may declare no more.
    ///
    /// Said rather than implied, because the alternative reading is the dangerous one: this is
    /// not a kill switch for a running program's exports. Shutting those is `port_table::shut`,
    /// and a caller who wanted that and got this would believe a flow had stopped.
    pub(crate) fn withdraw(&mut self, circle: circle_id) -> Result<(), exposure_error> {
        let slot = self
            .slots
            .iter()
            .position(|held| held.is(circle))
            .ok_or(exposure_error::not_admitted)?;
        self.slots[slot].active = false;
        Ok(())
    }

    /// The first link, asked: may this program declare this port?
    fn permits(&self, circle: circle_id, emits: u64, already: usize) -> Result<(), exposure_error> {
        let held = self
            .slots
            .iter()
            .find(|held| held.is(circle))
            .ok_or(exposure_error::not_admitted)?;
        if already >= held.ports {
            return Err(exposure_error::no_ports_allowed);
        }
        if emits & held.must_emit != held.must_emit {
            return Err(exposure_error::under_declared);
        }
        Ok(())
    }

    pub(crate) fn admitted(&self) -> usize {
        self.slots.iter().filter(|held| held.active).count()
    }
}

/// How many export ports the kernel holds.
pub(crate) const port_capacity: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum port_error {
    no_capacity,
    generation_exhausted,
    /// The reference names no live port, or one from a previous generation.
    no_such_port,
    /// The port is shut: nothing may leave through it at present.
    shut,
    /// The first link refused: this program may not offer this. See [`exposure_error`].
    not_exposed(exposure_error),
}

#[derive(Clone, Copy)]
struct port_slot {
    active: bool,
    open: bool,
    generation: u64,
    circle_slot: usize,
    circle_generation: u64,
    endpoint_slot: usize,
    endpoint_generation: u64,
    emits: u64,
}

impl port_slot {
    const fn empty() -> Self {
        Self {
            active: false,
            open: false,
            generation: 0,
            circle_slot: 0,
            circle_generation: 0,
            endpoint_slot: 0,
            endpoint_generation: 0,
            emits: 0,
        }
    }

    fn belongs_to(&self, circle: circle_id) -> bool {
        self.active
            && self.circle_slot == circle.slot()
            && self.circle_generation == circle.generation_value()
    }
}

/// The second link: may this leave the program that holds it, and as what?
///
/// An export port is a hole in a program's side, and this is the register of them. Two questions
/// live here, and they are usually confused with each other:
///
/// - **May anything leave at all.** A port can be shut, and a shut port emits nothing however
///   well bonded its far end is. This is the program's own boundary, which is the thing a
///   process used to be.
/// - **As what.** A port declares the classification of everything that leaves through it, once,
///   where a person can read it — and every value it emits carries exactly that.
///
/// The second is why this link has to exist for the third to mean anything. Link 3 enforces what
/// a label says; if the sender wrote the label, link 3 enforces the sender's opinion of itself.
/// Declaring it at the port moves the claim to where it can be read in advance and checked
/// against what the program is for, instead of arriving attached to the value that wants out.
pub(crate) struct port_table {
    slots: [port_slot; port_capacity],
}

impl port_table {
    pub(crate) const fn new() -> Self {
        Self {
            slots: [port_slot::empty(); port_capacity],
        }
    }

    /// Declare a port, and what everything leaving through it carries.
    ///
    /// The first link is asked here rather than only at admission, because a declaration made
    /// later is still the program saying what it offers. A program admitted as handling
    /// something cannot declare a port that carries less, and a program admitted to export
    /// nothing cannot declare one at all.
    pub(crate) fn declare(
        &mut self,
        exposures: &exposure_table,
        circle: circle_id,
        endpoint: endpoint_id,
        emits: u64,
    ) -> Result<port_id, port_error> {
        let already = self
            .slots
            .iter()
            .filter(|held| held.belongs_to(circle))
            .count();
        exposures
            .permits(circle, emits, already)
            .map_err(port_error::not_exposed)?;
        let slot = self
            .slots
            .iter()
            .position(|held| !held.active)
            .ok_or(port_error::no_capacity)?;
        let generation =
            next_generation(self.slots[slot].generation).ok_or(port_error::generation_exhausted)?;
        self.slots[slot] = port_slot {
            active: true,
            open: true,
            generation: generation.get(),
            circle_slot: circle.slot(),
            circle_generation: circle.generation_value(),
            endpoint_slot: endpoint.slot(),
            endpoint_generation: endpoint.generation_value(),
            emits,
        };
        Ok(port_id::from_parts(slot, generation))
    }

    /// Shut a port. Nothing leaves through it until it is opened again.
    ///
    /// Distinct from revoking a bond, and both are needed: shutting the port stops the value
    /// leaving its program at all, while revoking the bond stops it reaching one particular
    /// destination. A program withdrawing a capability wants the first; a person withdrawing an
    /// agreement wants the second.
    pub(crate) fn shut(&mut self, port: port_id) -> Result<(), port_error> {
        let slot = self.live_slot(port)?;
        self.slots[slot].open = false;
        Ok(())
    }

    pub(crate) fn open(&mut self, port: port_id) -> Result<(), port_error> {
        let slot = self.live_slot(port)?;
        self.slots[slot].open = true;
        Ok(())
    }

    /// The second link, asked — and the only way a label comes into existence.
    ///
    /// The caller names a port and receives what that port declares. It cannot name the
    /// classification, which is the point: a value's classification is a fact about where it came
    /// from, not a statement by whoever is carrying it.
    pub(crate) fn emit(&self, port: port_id) -> Result<label, port_error> {
        let slot = self.live_slot(port)?;
        let held = &self.slots[slot];
        if !held.open {
            return Err(port_error::shut);
        }
        let origin = endpoint_id::try_from_parts(held.endpoint_slot, held.endpoint_generation)
            .ok_or(port_error::no_such_port)?;
        Ok(label::new(origin, held.emits))
    }

    /// Whether this port is that program's.
    ///
    /// Asked before a port is used to send, so that naming somebody else's port is not a way to
    /// borrow their label. A program may choose which of *its* ports a value leaves by, and the
    /// choice is bounded because every one of them was declared inside an exposure it did not
    /// write.
    pub(crate) fn belongs_to(&self, port: port_id, circle: circle_id) -> bool {
        self.live_slot(port)
            .is_ok_and(|slot| self.slots[slot].belongs_to(circle))
    }

    /// The endpoint values leave this port by.
    pub(crate) fn endpoint_of(&self, port: port_id) -> Option<endpoint_id> {
        let slot = self.live_slot(port).ok()?;
        endpoint_id::try_from_parts(
            self.slots[slot].endpoint_slot,
            self.slots[slot].endpoint_generation,
        )
    }

    pub(crate) fn live(&self) -> usize {
        self.slots.iter().filter(|held| held.active).count()
    }

    fn live_slot(&self, port: port_id) -> Result<usize, port_error> {
        let slot = port.slot();
        let held = self.slots.get(slot).ok_or(port_error::no_such_port)?;
        if !held.active || held.generation != port.generation_value() {
            return Err(port_error::no_such_port);
        }
        Ok(slot)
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

    fn circle(slot: usize, generation: u64) -> circle_id {
        circle_id::try_from_parts(slot, generation).expect("nonzero generation")
    }

    /// A program admitted to offer ports freely, so a test about one link stays about that link.
    fn admitted(must_emit: u64) -> (exposure_table, circle_id) {
        let mut exposures = exposure_table::new();
        let program = circle(0, 1);
        exposures
            .admit(actor::host, program, must_emit, port_capacity)
            .expect("admitted");
        (exposures, program)
    }

    #[test]
    fn a_value_carries_what_its_port_declared_and_not_what_a_sender_says() {
        let (exposures, program) = admitted(0);
        let mut ports = port_table::new();
        let home = endpoint(4, 9);
        let port = ports
            .declare(&exposures, program, home, 0b1010)
            .expect("declared");
        let value = ports.emit(port).expect("an open port emits");
        assert_eq!(
            value.tags(),
            0b1010,
            "the classification is a fact about where the value came from"
        );
        assert_eq!(value.origin(), Some(home));
        assert_eq!(
            ports.emit(port).expect("again"),
            value,
            "a port emits the same classification every time, or it is not a declaration"
        );
    }

    #[test]
    fn a_shut_port_emits_nothing_however_well_bonded_its_far_end_is() {
        let (exposures, program) = admitted(0);
        let mut ports = port_table::new();
        let home = endpoint(0, 1);
        let port = ports
            .declare(&exposures, program, home, 0)
            .expect("declared");
        assert!(ports.emit(port).is_ok());

        ports.shut(port).expect("shut");
        assert_eq!(
            ports.emit(port),
            Err(port_error::shut),
            "a program's own boundary is the thing a process used to be, and it has to hold \
             before any question about destinations is reached"
        );

        ports.open(port).expect("opened");
        assert!(ports.emit(port).is_ok(), "a shut port can be opened again");
    }

    #[test]
    fn shutting_a_port_and_revoking_a_bond_are_different_withdrawals() {
        let (exposures, program) = admitted(0);
        let mut ports = port_table::new();
        let mut bonds = bond_table::new();
        let from = endpoint(0, 1);
        let to = endpoint(1, 1);
        let port = ports
            .declare(&exposures, program, from, 0)
            .expect("declared");
        let bond = bonds.bind(watched(), from, to, 0).expect("bound");
        let value = ports.emit(port).expect("emitted");

        // The bond is withdrawn: this value may not reach *that* destination.
        bonds.revoke(bond).expect("revoked");
        assert!(
            !bonds
                .may_carry(
                    flow {
                        bond,
                        origin: from,
                        value
                    },
                    to
                )
                .allowed
        );
        assert!(
            ports.emit(port).is_ok(),
            "the program may still emit; it is the agreement about one destination that went"
        );

        // The port is shut: nothing leaves the program at all.
        ports.shut(port).expect("shut");
        assert_eq!(ports.emit(port), Err(port_error::shut));
    }

    #[test]
    fn a_reused_port_slot_does_not_inherit_the_declaration_it_replaced() {
        let (exposures, program) = admitted(0);
        let mut ports = port_table::new();
        let home = endpoint(2, 3);
        let first = ports
            .declare(&exposures, program, home, u64::MAX)
            .expect("declared");
        ports.shut(first).expect("shut");
        // Shutting does not free the slot; the declaration is still live and still shut.
        assert_eq!(ports.live(), 1);
        assert_eq!(ports.emit(first), Err(port_error::shut));

        let second = ports
            .declare(&exposures, program, home, 0)
            .expect("a second declaration");
        assert_ne!(first.slot(), second.slot());
        assert_eq!(
            ports.emit(second).expect("emitted").tags(),
            0,
            "a new port carries its own declaration and nothing from any other"
        );
    }

    #[test]
    fn ports_are_a_fixed_resource_and_say_so_when_spent() {
        // Admitted to more ports than the kernel holds, so the table's own limit is what bites.
        // The program's ceiling is a separate limit with its own test.
        let mut exposures = exposure_table::new();
        let program = circle(0, 1);
        exposures
            .admit(actor::host, program, 0, port_capacity + 1)
            .expect("admitted");
        let mut ports = port_table::new();
        let home = endpoint(0, 1);
        for index in 0..port_capacity {
            ports
                .declare(&exposures, program, home, 0)
                .unwrap_or_else(|_| panic!("port {index} within capacity"));
        }
        assert_eq!(
            ports.declare(&exposures, program, home, 0),
            Err(port_error::no_capacity)
        );
    }

    #[test]
    fn an_unclassified_value_restricts_no_use_whatever_the_rules_say() {
        let rules = purpose_table::new();
        let mut ports = port_table::new();
        let (exposures, program) = admitted(0);
        let unclassified = ports
            .declare(&exposures, program, endpoint(0, 1), 0)
            .and_then(|port| ports.emit(port))
            .expect("emitted");

        for purpose in [0u32, 7, u32::MAX] {
            let answer = rules.may_use(unclassified, purpose);
            assert!(
                answer.allowed,
                "default-deny is right for movement and wrong here: refusing this would be \
                 inventing a restriction nobody expressed"
            );
        }
    }

    #[test]
    fn a_classified_value_may_be_used_only_for_a_purpose_somebody_named() {
        let mut rules = purpose_table::new();
        let mut ports = port_table::new();
        let mut exposures = exposure_table::new();
        let program = circle(0, 1);
        exposures
            .admit(actor::host, program, 0, 2)
            .expect("admitted");
        let personal = ports
            .declare(&exposures, program, endpoint(0, 1), 0b01)
            .and_then(|port| ports.emit(port))
            .expect("emitted");

        // Nothing said yet.
        let silence = rules.may_use(personal, 5);
        assert!(!silence.allowed);
        assert!(
            silence.remedy.is_some(),
            "a refusal a person cannot act on is a dead end, not a decision"
        );

        rules.rule(actor::host, 5, 0b01).expect("ruled");
        assert!(rules.may_use(personal, 5).allowed);
        assert!(
            !rules.may_use(personal, 6).allowed,
            "a rule is for the purpose it names and not for purposes near it"
        );
    }

    #[test]
    fn a_purpose_given_one_classification_does_not_get_another_alongside_it() {
        let mut rules = purpose_table::new();
        let mut ports = port_table::new();
        let mut exposures = exposure_table::new();
        let program = circle(0, 1);
        exposures
            .admit(actor::host, program, 0, 2)
            .expect("admitted");
        rules.rule(actor::host, 1, 0b01).expect("ruled");

        let both = ports
            .declare(&exposures, program, endpoint(0, 1), 0b11)
            .and_then(|port| ports.emit(port))
            .expect("emitted");
        assert!(
            !rules.may_use(both, 1).allowed,
            "a value carrying two classifications needs both permitted, or the second one was \
             laundered by travelling next to the first"
        );
    }

    #[test]
    fn deciding_what_a_purpose_may_use_needs_somebody_watching() {
        let mut rules = purpose_table::new();
        assert_eq!(
            rules.rule(actor::agent { attended: false }, 1, u64::MAX),
            Err(purpose_error::unattended),
            "granting a purpose every classification is exactly the decision that should not be \
             made by a program at three in the morning"
        );
        assert_eq!(rules.ruled(), 0);
    }

    #[test]
    fn a_purpose_rule_is_replaced_by_re_ruling_rather_than_amended() {
        let mut rules = purpose_table::new();
        rules.rule(actor::host, 1, 0b01).expect("ruled");
        assert_eq!(
            rules.rule(actor::host, 1, u64::MAX),
            Err(purpose_error::already_ruled)
        );
        rules.withdraw(1).expect("withdrawn");
        assert_eq!(rules.ruled(), 0);
        assert!(rules.rule(actor::host, 1, u64::MAX).is_ok());
    }

    #[test]
    fn purpose_rules_are_a_fixed_resource_and_say_so_when_spent() {
        let mut rules = purpose_table::new();
        for purpose in 0..purpose_capacity as u32 {
            rules
                .rule(actor::host, purpose, 0)
                .expect("within capacity");
        }
        assert_eq!(
            rules.rule(actor::host, purpose_capacity as u32, 0),
            Err(purpose_error::no_capacity)
        );
        assert_eq!(rules.withdraw(9_999), Err(purpose_error::no_such_purpose));
    }

    #[test]
    fn a_program_declares_no_more_ports_than_it_was_admitted_to() {
        let mut exposures = exposure_table::new();
        let program = circle(0, 1);
        exposures
            .admit(actor::host, program, 0, 1)
            .expect("admitted");
        let mut ports = port_table::new();
        let home = endpoint(0, 1);

        ports
            .declare(&exposures, program, home, 0)
            .expect("the one port it was admitted to");
        assert_eq!(
            ports.declare(&exposures, program, home, 0),
            Err(port_error::not_exposed(exposure_error::no_ports_allowed)),
            "the program's own ceiling must bite before the kernel's, or the ceiling is advice"
        );
    }

    #[test]
    fn a_program_cannot_declare_less_than_it_was_admitted_as_handling() {
        let mut exposures = exposure_table::new();
        let program = circle(0, 1);
        // Admitted as handling two classifications.
        exposures
            .admit(actor::host, program, 0b110, 4)
            .expect("admitted");
        let mut ports = port_table::new();
        let home = endpoint(0, 1);

        for short in [0u64, 0b010, 0b100, 0b001] {
            assert_eq!(
                ports.declare(&exposures, program, home, short),
                Err(port_error::not_exposed(exposure_error::under_declared)),
                "declaring {short:#b} would launder a classification by forgetting to mention it"
            );
        }
        assert!(
            ports.declare(&exposures, program, home, 0b110).is_ok(),
            "exactly what it was admitted as handling is enough"
        );
        assert!(
            ports.declare(&exposures, program, home, 0b111).is_ok(),
            "more is conservative, and costs only an unnecessary consent"
        );
    }

    #[test]
    fn a_program_nothing_admitted_offers_nothing() {
        let exposures = exposure_table::new();
        let mut ports = port_table::new();
        assert_eq!(
            ports.declare(&exposures, circle(0, 1), endpoint(0, 1), 0),
            Err(port_error::not_exposed(exposure_error::not_admitted)),
            "default-deny: a program offers nothing until somebody decided what it may offer"
        );
    }

    #[test]
    fn a_program_admitted_to_export_nothing_declares_nothing() {
        let mut exposures = exposure_table::new();
        let program = circle(0, 1);
        exposures
            .admit(actor::host, program, 0, 0)
            .expect("admitted");
        let mut ports = port_table::new();
        assert_eq!(
            ports.declare(&exposures, program, endpoint(0, 1), 0),
            Err(port_error::not_exposed(exposure_error::no_ports_allowed)),
            "exporting nothing is the right answer for most programs, not a degenerate one"
        );
    }

    #[test]
    fn deciding_what_a_program_may_offer_needs_somebody_watching() {
        let mut exposures = exposure_table::new();
        assert_eq!(
            exposures.admit(actor::agent { attended: false }, circle(0, 1), 0, 1),
            Err(exposure_error::unattended)
        );
        assert_eq!(exposures.admitted(), 0);
    }

    #[test]
    fn an_exposure_is_replaced_by_readmission_rather_than_amended() {
        let mut exposures = exposure_table::new();
        let program = circle(0, 1);
        exposures
            .admit(actor::host, program, 0b1, 1)
            .expect("admitted");
        assert_eq!(
            exposures.admit(actor::host, program, 0, 8),
            Err(exposure_error::already_admitted),
            "quietly widening a live admission is how a program grows rights nobody granted"
        );
        exposures.withdraw(program).expect("withdrawn");
        assert_eq!(exposures.admitted(), 0);
        assert!(exposures.admit(actor::host, program, 0, 8).is_ok());
    }

    #[test]
    fn withdrawing_an_admission_does_not_shut_the_ports_already_open() {
        let mut exposures = exposure_table::new();
        let program = circle(0, 1);
        exposures
            .admit(actor::host, program, 0, 2)
            .expect("admitted");
        let mut ports = port_table::new();
        let home = endpoint(0, 1);
        let port = ports
            .declare(&exposures, program, home, 0)
            .expect("declared");

        exposures.withdraw(program).expect("withdrawn");
        assert!(
            ports.emit(port).is_ok(),
            "withdrawal is not a kill switch, and a caller who believed it was would believe a \
             flow had stopped"
        );
        assert_eq!(
            ports.declare(&exposures, program, home, 0),
            Err(port_error::not_exposed(exposure_error::not_admitted)),
            "it may declare no more, which is what withdrawal does mean"
        );
    }

    #[test]
    fn a_reference_to_no_live_port_emits_nothing() {
        let ports = port_table::new();
        let absent = crate::identity::port_id::try_from_parts(0, 1).expect("nonzero");
        assert_eq!(ports.emit(absent), Err(port_error::no_such_port));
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
                value: label::new(from, 0),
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
                            value: label::new(from, tags)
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
                    value: label::new(from, tags),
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
                        value: label::new(from, 0)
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
                        value: label::new(from, 0)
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
                        value: label::new(elsewhere, 0)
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
                        value: label::new(to, 0)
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
                        value: label::new(from, 0)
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
                        value: label::new(from, 0)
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
                        value: label::new(from, 0)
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
                        value: label::new(from, 0)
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
                        value: label::new(from, 0)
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
