#![cfg_attr(not(test), allow(dead_code))]

//! The fifth link: may *this actor* do this, unattended?
//!
//! [ADR 0175](../../docs/adr/0175-enforce-authority-at-every-link-of-a-transaction.md) and
//! [transaction-authority](../../specs/system/transaction-authority.md) describe five links
//! at which a transaction is authorized. This is the last of them, and it is asked separately
//! from the others on purpose: an operation can be entirely within a vessel's rights and still
//! be one that should not happen with nobody watching.
//!
//! The rights check answers "was this conferred". This answers "should it happen now". Both,
//! or neither is a boundary.
//!
//! ## The kernel does not classify
//!
//! What an operation costs if it is wrong is policy, and ADR 0175 keeps policy above the
//! kernel exactly as ADR 0040 keeps identity policy above it. So the kernel owns no table of
//! operations and no opinion about any of them: a grant that confers rights to an agent must
//! also state what each of those rights costs, and the kernel enforces what the grant says.
//!
//! The one judgement the kernel does make is the one that is about the world rather than about
//! any particular operation: an unattended actor may do what is visible and reversible and may
//! not do what is neither. That is in [`consequence::unattended`], it is the same rule the
//! Antimatter prototype ran, and it is deliberately not configurable — a policy that can grant
//! itself attendance is not a policy.
//!
//! ## Attendance is asserted, not observed
//!
//! Recorded here as plainly as in the ADR, because this is the file somebody will read when
//! they want to know what the guarantee is: nothing in this kernel can presently tell whether
//! a person is really watching. The grant says so, and the grant is made by a supervisor that
//! could be wrong or could be lying.
//!
//! So this bounds honest actors and does not resist dishonest ones. It is worth having anyway —
//! most failures are honest — but it must not be described as containment, and a claim that it
//! is needs the observation problem solved first.

use anomalous_abi::rite_rights;

/// Who is asking. The same request from different parties can get different answers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum actor {
    /// A person, at the machine, acting directly. Attended by definition.
    person,
    /// An agent acting for somebody. `attended` carries almost all of the policy: a person who
    /// can see what is happening can stop it, and nobody can stop an unattended agent at three
    /// in the morning. That difference does more work than any trust score, and unlike a trust
    /// score it is a fact about the world rather than an opinion about a program.
    agent { attended: bool },
    /// The system itself: restoring state, migrating, cleaning up after a failure. Not a
    /// trusted *program* — a part of the kernel's own operation, which has no one to ask.
    host,
}

impl actor {
    /// Can somebody see this happen and stop it?
    pub(crate) const fn is_attended(self) -> bool {
        match self {
            Self::person => true,
            Self::agent { attended } => attended,
            Self::host => true,
        }
    }
}

/// What an operation costs if it is wrong.
///
/// Not a trust level and not a severity: a question about reversibility and reach, which is
/// what actually decides whether something should happen with nobody present. The five are
/// the Antimatter prototype's, unchanged, because one vocabulary across the system is the
/// point — two drift, and the gap between them is where the incident happens.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(crate) enum consequence {
    /// Local, bounded in reach, and visible the instant it happens.
    arrangement = 0,
    /// Persists, affects one surface, and is easily put back.
    preference = 1,
    /// Runs code, or starts something that runs code.
    execute = 2,
    /// Leaves the machine, or is seen by somebody who is not the supervisor.
    outward = 3,
    /// Destroys something a person would have to recreate by hand.
    destructive = 4,
}

impl consequence {
    /// May an unattended actor do this without being asked?
    ///
    /// Arrangement and preference: yes. They are visible, reversible, and refusing them would
    /// make an agent useless at the one job it is most obviously for.
    ///
    /// Execute, outward and destructive: no. Not because an agent is untrusted, but because
    /// these three cannot be undone by noticing afterwards — and noticing afterwards is the
    /// only safeguard an unattended session has.
    pub(crate) const fn unattended(self) -> bool {
        match self {
            Self::arrangement | Self::preference => true,
            Self::execute | Self::outward | Self::destructive => false,
        }
    }

    const fn from_raw(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::arrangement),
            1 => Some(Self::preference),
            2 => Some(Self::execute),
            3 => Some(Self::outward),
            4 => Some(Self::destructive),
            _ => None,
        }
    }

    /// For the ledger and for a reader: the word, not the number.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::arrangement => "arrangement",
            Self::preference => "preference",
            Self::execute => "execute",
            Self::outward => "outward",
            Self::destructive => "destructive",
        }
    }
}

/// Every right a grant can confer has a consequence, and a grant for an agent must say so.
///
/// Indexed by the bit position of a [`rite_rights`] flag, so adding a right to the ABI without
/// classifying it here is caught by [`act_authority::try_new`] rather than defaulting to
/// something permissive.
/// How many of `rite_rights`' bits this link has a consequence for.
///
/// Every right in `rite_rights::known` must be inside this, or `cost_of` returns `None` for it
/// and the fifth link refuses the operation for ever. That is the right way to fail, and it is a
/// trap worth naming: a right added to the ABI without a consequence added here produces an
/// operation that is fully implemented, fully granted and permanently denied.
pub(crate) const classified_rights: usize = 11;

/// Why a decision went the way it did.
///
/// `because` is required for a grant as much as for a refusal. A permission system nobody can
/// read is a permission system nobody supervises, and supervision is the entire reason to have
/// one. `remedy` answers "what would make this allowed" wherever that question has an answer,
/// because a refusal that cannot say trains a caller to retry until something works.
///
/// Both are `&'static str`: the kernel allocates nothing, and a reason assembled from borrowed
/// fragments is a reason that can dangle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct verdict {
    pub(crate) allowed: bool,
    pub(crate) because: &'static str,
    pub(crate) remedy: Option<&'static str>,
}

/// The actor a grant was made to, and what the grant's rights cost.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct act_authority {
    who: actor,
    /// One consequence per classified right, by bit position.
    costs: [u8; classified_rights],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum act_error {
    /// A right in the grant has no consequence, or a consequence is not a known value.
    unclassified_right,
}

impl act_authority {
    /// The kernel acting as itself.
    ///
    /// Every existing grant is this, which is why introducing this link changes no behaviour
    /// that is already qualified. The host's costs are never consulted — it is attended by
    /// definition — so they are the least surprising value rather than a claim.
    pub(crate) const fn host() -> Self {
        Self {
            who: actor::host,
            costs: [consequence::arrangement as u8; classified_rights],
        }
    }

    /// A grant to a person or an agent, with the cost of each right it confers.
    ///
    /// `costs` is given for every classified right, not only the conferred ones, so that a
    /// later widening of the rights mask cannot silently pick up an unclassified entry.
    pub(crate) const fn try_new(
        who: actor,
        costs: [u8; classified_rights],
    ) -> Result<Self, act_error> {
        let mut index = 0;
        while index < classified_rights {
            if consequence::from_raw(costs[index]).is_none() {
                return Err(act_error::unclassified_right);
            }
            index += 1;
        }
        Ok(Self { who, costs })
    }

    pub(crate) const fn who(self) -> actor {
        self.who
    }

    /// What this grant says the given right costs, if it is one single classified right.
    ///
    /// A mask naming more than one right has no single answer, and guessing one — the highest,
    /// the first — would be the kernel classifying after all. The caller asks about the right
    /// the operation actually required, which is always exactly one.
    pub(crate) const fn cost_of(self, right: u64) -> Option<consequence> {
        if right == 0 || right & (right - 1) != 0 || right & !rite_rights::known != 0 {
            return None;
        }
        let position = right.trailing_zeros() as usize;
        if position >= classified_rights {
            return None;
        }
        consequence::from_raw(self.costs[position])
    }

    /// The fifth link, asked.
    ///
    /// Returns a verdict rather than a bool so that the reason survives to the ledger and to
    /// whatever has to explain the refusal. A caller that only wants the answer reads
    /// `verdict::allowed`; a caller that has to tell somebody why reads the rest.
    pub(crate) fn act(self, right: u64) -> verdict {
        let Some(cost) = self.cost_of(right) else {
            return verdict {
                allowed: false,
                because: "that operation's right is not one this grant classified",
                remedy: Some("make the grant again, stating what the right costs"),
            };
        };

        if self.who.is_attended() {
            return verdict {
                allowed: true,
                because: "somebody is watching, and can stop this",
                remedy: None,
            };
        }

        if cost.unattended() {
            return verdict {
                allowed: true,
                because: "visible and reversible, so noticing afterwards is enough",
                remedy: None,
            };
        }

        verdict {
            allowed: false,
            because: match cost {
                consequence::execute => "running code unattended cannot be undone by noticing",
                consequence::outward => "this leaves the machine, and cannot be taken back",
                consequence::destructive => "this destroys work nobody could restore by hand",
                // Unreachable: both remaining values returned above.
                consequence::arrangement | consequence::preference => "refused by policy",
            },
            remedy: Some("ask while somebody is watching, or have a person grant it"),
        }
    }
}

/// How many decisions one vessel incarnation keeps.
///
/// Small on purpose: this is a bounded recent record, not an audit log, and sizing it as though
/// it were one would be a claim the kernel cannot keep.
pub(crate) const act_ledger_capacity: usize = 16;

/// One decision, as it was made.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct act_entry {
    /// The rite sequence the decision belongs to, which is already this channel's attribution key.
    pub(crate) sequence: u64,
    pub(crate) operation: u16,
    /// Absent when the grant never classified the right, which is itself the reason it was refused.
    pub(crate) cost: Option<consequence>,
    pub(crate) who: actor,
    pub(crate) allowed: bool,
    pub(crate) because: &'static str,
}

/// What this vessel incarnation was allowed and refused, most recent last.
///
/// **Grants are recorded, not only refusals.** A record of refusals describes the things that did
/// not happen; after something goes wrong the useful question is what succeeded, and that has to
/// have been written down before anybody knew to look for it. This is the part of a permission
/// system that is easiest to leave out and least replaceable afterwards.
///
/// ## It says when it has forgotten
///
/// The ring overwrites, because a kernel cannot grow one. What it will not do is overwrite
/// silently: `dropped` counts every decision that fell off the end, so a reader is never shown a
/// partial record that looks complete. An audit record that quietly loses entries is worse than
/// no audit record, because it is believed.
///
/// ## What this is not
///
/// Not durable, not aggregated, and not an audit log. It lives in kernel memory, dies with the
/// incarnation, and there is one per channel rather than one for the machine — so it answers
/// "what happened to this vessel, recently" and cannot answer "what happened to this machine".
/// A durable, machine-wide record is unbuilt and needs its own decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct act_ledger {
    entries: [Option<act_entry>; act_ledger_capacity],
    next: usize,
    written: u64,
    dropped: u64,
}

impl act_ledger {
    pub(crate) const fn new() -> Self {
        Self {
            entries: [None; act_ledger_capacity],
            next: 0,
            written: 0,
            dropped: 0,
        }
    }

    /// Record one decision, whichever way it went.
    pub(crate) fn record(&mut self, entry: act_entry) {
        if self.entries[self.next].is_some() {
            self.dropped = self.dropped.saturating_add(1);
        }
        self.entries[self.next] = Some(entry);
        self.next = (self.next + 1) % act_ledger_capacity;
        self.written = self.written.saturating_add(1);
    }

    /// Every decision still held, oldest first.
    pub(crate) fn held(&self) -> impl Iterator<Item = act_entry> + '_ {
        (0..act_ledger_capacity).filter_map(move |step| {
            let slot = (self.next + step) % act_ledger_capacity;
            self.entries[slot]
        })
    }

    /// How many decisions were made, including those no longer held.
    pub(crate) const fn written(&self) -> u64 {
        self.written
    }

    /// How many fell off the end. Nonzero means `held` is a window, not the whole story.
    pub(crate) const fn dropped(&self) -> u64 {
        self.dropped
    }

    /// The most recent refusal, which is what somebody debugging a denied rite came to find.
    pub(crate) fn last_refusal(&self) -> Option<act_entry> {
        self.held().filter(|entry| !entry.allowed).last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn costs(value: consequence) -> [u8; classified_rights] {
        [value as u8; classified_rights]
    }

    fn agent(attended: bool, value: consequence) -> act_authority {
        act_authority::try_new(actor::agent { attended }, costs(value)).expect("classified")
    }

    #[test]
    fn an_attended_actor_may_do_anything_the_rights_conferred() {
        for value in [
            consequence::arrangement,
            consequence::preference,
            consequence::execute,
            consequence::outward,
            consequence::destructive,
        ] {
            for who in [actor::person, actor::agent { attended: true }, actor::host] {
                let authority = act_authority::try_new(who, costs(value)).expect("classified");
                let answer = authority.act(rite_rights::console_write);
                assert!(
                    answer.allowed,
                    "{who:?} was refused {} while attended; the fifth link is about attendance, \
                     not about which party is asking",
                    value.name()
                );
                assert!(!answer.because.is_empty());
            }
        }
    }

    #[test]
    fn an_unattended_agent_may_do_what_is_visible_and_reversible() {
        for value in [consequence::arrangement, consequence::preference] {
            let answer = agent(false, value).act(rite_rights::display_update);
            assert!(
                answer.allowed,
                "refusing {} unattended makes an agent useless at the job it is most obviously \
                 for",
                value.name()
            );
        }
    }

    #[test]
    fn an_unattended_agent_may_not_do_what_noticing_cannot_undo() {
        for value in [
            consequence::execute,
            consequence::outward,
            consequence::destructive,
        ] {
            let answer = agent(false, value).act(rite_rights::semantic_surface_submit);
            assert!(!answer.allowed, "{} was allowed unattended", value.name());
            assert!(
                answer.remedy.is_some(),
                "a refusal that cannot say what would make it allowed trains a caller to retry \
                 until something works"
            );
            assert_ne!(
                answer.because,
                "refused by policy",
                "{} fell through to the unreachable arm, so its reason is the generic one",
                value.name()
            );
        }
    }

    #[test]
    fn every_verdict_says_why_whichever_way_it_went() {
        for attended in [true, false] {
            for value in [
                consequence::arrangement,
                consequence::preference,
                consequence::execute,
                consequence::outward,
                consequence::destructive,
            ] {
                let answer = agent(attended, value).act(rite_rights::console_write);
                assert!(
                    !answer.because.is_empty(),
                    "a decision nobody can read is a decision nobody supervises"
                );
                assert_eq!(
                    answer.allowed,
                    answer.remedy.is_none(),
                    "a grant needs no remedy and a refusal always does"
                );
            }
        }
    }

    #[test]
    fn a_grant_must_classify_every_right_it_could_confer() {
        let mut unknown = costs(consequence::arrangement);
        unknown[3] = 9;
        assert_eq!(
            act_authority::try_new(actor::person, unknown),
            Err(act_error::unclassified_right),
            "an unknown consequence must be refused at the grant, not defaulted at the check"
        );
    }

    #[test]
    fn a_mask_of_several_rights_has_no_single_cost() {
        let authority = agent(false, consequence::arrangement);
        let both = rite_rights::console_write | rite_rights::display_update;
        assert_eq!(authority.cost_of(both), None);
        let answer = authority.act(both);
        assert!(
            !answer.allowed,
            "guessing one cost for a mask would be the kernel classifying after all"
        );
    }

    #[test]
    fn an_unknown_right_is_refused_rather_than_classified() {
        let authority = agent(true, consequence::arrangement);
        let unknown = 1u64 << 40;
        assert_eq!(authority.cost_of(unknown), None);
        let answer = authority.act(unknown);
        assert!(
            !answer.allowed,
            "attendance must not rescue a right the grant never classified"
        );
    }

    fn entry(sequence: u64, allowed: bool) -> act_entry {
        act_entry {
            sequence,
            operation: 1,
            cost: Some(consequence::arrangement),
            who: actor::host,
            allowed,
            because: "because",
        }
    }

    #[test]
    fn the_ledger_records_what_was_allowed_and_not_only_what_was_refused() {
        let mut ledger = act_ledger::new();
        ledger.record(entry(1, true));
        ledger.record(entry(2, false));
        let held: [act_entry; 2] = [
            ledger.held().next().expect("first"),
            ledger.held().nth(1).expect("second"),
        ];
        assert!(
            held[0].allowed,
            "a record of refusals describes only the things that did not happen; after an \
             incident the question is what succeeded"
        );
        assert!(!held[1].allowed);
        assert_eq!(ledger.written(), 2);
        assert_eq!(ledger.dropped(), 0);
    }

    #[test]
    fn the_ledger_says_when_it_has_forgotten_rather_than_looking_complete() {
        let mut ledger = act_ledger::new();
        let overrun = act_ledger_capacity + 5;
        for step in 0..overrun {
            ledger.record(entry(step as u64, true));
        }
        assert_eq!(ledger.held().count(), act_ledger_capacity);
        assert_eq!(ledger.written(), overrun as u64);
        assert_eq!(
            ledger.dropped(),
            5,
            "an audit record that quietly loses entries is worse than none, because it is \
             believed"
        );
        let oldest = ledger.held().next().expect("a held entry");
        assert_eq!(
            oldest.sequence, 5,
            "held must be the most recent window, oldest first"
        );
    }

    #[test]
    fn the_ledger_keeps_decisions_in_the_order_they_were_made() {
        let mut ledger = act_ledger::new();
        for step in 0..act_ledger_capacity {
            ledger.record(entry(step as u64, true));
        }
        for (step, held) in ledger.held().enumerate() {
            assert_eq!(held.sequence, step as u64);
        }
    }

    #[test]
    fn the_last_refusal_is_the_most_recent_one() {
        let mut ledger = act_ledger::new();
        ledger.record(entry(1, false));
        ledger.record(entry(2, true));
        ledger.record(entry(3, false));
        ledger.record(entry(4, true));
        assert_eq!(
            ledger.last_refusal().expect("a refusal").sequence,
            3,
            "somebody debugging a denied rite came to find the one that just happened"
        );
    }

    #[test]
    fn an_empty_ledger_holds_nothing_and_admits_nothing_was_lost() {
        let ledger = act_ledger::new();
        assert_eq!(ledger.held().count(), 0);
        assert_eq!(ledger.written(), 0);
        assert_eq!(ledger.dropped(), 0);
        assert_eq!(ledger.last_refusal(), None);
    }

    #[test]
    fn the_host_is_attended_and_every_existing_grant_is_the_host() {
        let authority = act_authority::host();
        assert_eq!(authority.who(), actor::host);
        assert!(authority.who().is_attended());
        for right in [
            rite_rights::console_write,
            rite_rights::input_read,
            rite_rights::task_exit,
            rite_rights::task_yield,
            rite_rights::display_update,
            rite_rights::session_input_read,
            rite_rights::semantic_surface_submit,
            rite_rights::semantic_surface_read,
            rite_rights::port_declare,
            rite_rights::endpoint_send,
            rite_rights::endpoint_receive,
        ] {
            assert!(
                authority.act(right).allowed,
                "introducing this link must change no behaviour that is already qualified"
            );
        }
    }

    /// Every right the ABI knows has a place to be classified.
    ///
    /// This is the join that would otherwise ship broken, so it is worth saying what it catches.
    /// A right added to `rite_rights` without widening `classified_rights` produces an operation
    /// that is fully implemented, fully granted, and refused for ever by the fifth link --
    /// fail-closed, so nothing is unsafe, and invisible, because the operation simply never
    /// works and the refusal reads like a decision somebody made on purpose.
    ///
    /// It fails the right way round: a new right breaks this, and the fix is to decide what the
    /// right costs rather than to raise a number until it passes. ADR 0176's three link rights
    /// came through here.
    #[test]
    fn every_known_right_has_a_classified_position() {
        let authority = agent(true, consequence::outward);
        let mut remaining = rite_rights::known;
        let mut seen = 0;
        while remaining != 0 {
            let right = remaining & remaining.wrapping_neg();
            remaining &= remaining - 1;
            seen += 1;
            assert_eq!(
                authority.cost_of(right),
                Some(consequence::outward),
                "right {right:#x} has no classified position, so a grant could not state its cost"
            );
        }
        assert_eq!(
            seen, classified_rights,
            "the ABI gained a right without a place to classify it"
        );
    }
}
