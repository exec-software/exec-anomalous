// Nothing shipped calls `honour` yet, and nothing should until there is
// somewhere to read a grant from. The same line sits at the top of
// `identity.rs`, for the same reason: a bounded model built before the thing
// that uses it, kept compiling and kept tested.
#![cfg_attr(not(test), allow(dead_code))]

//! A grant, and every check on one that can be made today.
//!
//! [ADR 0370] gives the model: authority attaches to **acts** rather than to
//! parties, because root's fault was never power but that power was ambient.
//! A grant names an act class, a scope, and an expiry, and anything done under
//! it is attributable to it.
//!
//! [ADR 0370]: ../../docs/adr/0370-who-is-asking.md
//!
//! # Nothing here honours a grant, and that is the point
//!
//! Two of the checks cannot be made in this kernel:
//!
//! - **The signature.** There is no signature primitive here. `sha2` is a
//!   dependency but it is optional, enabled only by particular test features,
//!   and a hash is not a signature.
//! - **The expiry.** The clock is monotonic and tied to a timebase
//!   *generation* -- ticks since this boot, under an identity that does not
//!   survive a restart. A grant is written before boot and carries an absolute
//!   moment. **There is no wall clock here to compare it against.**
//!
//! Both therefore refuse, and a grant is honoured only when every check says
//! yes, so **no grant is honoured at all today**. That is the correct state and
//! it is held deliberately: without it, implementing the signature alone would
//! start honouring grants whose expiry still could not be judged, and nothing
//! would have said so.

/// Who a grant is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum party {
    /// Established once, at first run, with presence proved.
    owner,
    /// A first-class user of this system, and the one least able to prove
    /// presence and most able to be talked into asking.
    agent,
    /// Limited and sandboxed.
    guest,
    /// An unauthenticated channel. Reads, and cannot be the subject of a grant.
    nobody,
}

/// What a grant permits.
///
/// An act class, not an act: a grant permits *setting the firewall*, not one
/// particular rule. The scope narrows it; see `grant::over`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum act {
    /// Reach a repair surface, and nothing beyond it.
    ///
    /// Deliberately the narrowest thing a recovery can authorise. A recovery
    /// grant is presented exactly when the machine cannot remember having
    /// honoured one, so it must survive being replayed: replayed a thousand
    /// times, this still only ever reaches the repair surface.
    recover,
    read_the_firewall,
    set_the_firewall,
}

pub(crate) const fn act_named(what: act) -> &'static str {
    match what {
        act::recover => "recover",
        act::read_the_firewall => "read_the_firewall",
        act::set_the_firewall => "set_the_firewall",
    }
}

pub(crate) const fn party_named(who: party) -> &'static str {
    match who {
        party::owner => "owner",
        party::agent => "agent",
        party::guest => "guest",
        party::nobody => "nobody",
    }
}

/// How long a machine's name may be.
pub(crate) const machine_name_length: usize = 32;

/// How long a signature is. Sized for an Ed25519 signature, which is the
/// likely choice and not yet the made one -- picking the primitive is its own
/// decision, and this length is a placeholder that the check does not read.
pub(crate) const signature_length: usize = 64;

/// A grant as presented, before anything has been checked about it.
///
/// The compiler notices that `expires_at` and `signature` are never read and
/// it is **right**: they are carried and not read, deliberately, because
/// nothing here can judge either one. The allow records that rather than
/// hiding it, and `an_expiry_is_carried_and_not_read` and
/// `a_signature_is_carried_and_not_read` assert it from the other side -- they
/// fill each field with several values and require the answer not to change.
/// The day something reads them, those tests fail.
#[allow(
    dead_code,
    reason = "carried and not read until there is a clock and a primitive"
)]
#[derive(Clone, Copy)]
pub(crate) struct grant {
    /// Who may act under it.
    pub(crate) for_party: party,
    /// The act class it permits.
    pub(crate) permits: act,
    /// Which machine it was written for. A grant that does not name a machine
    /// is a grant that works on every machine, which is the thing a signature
    /// is supposed to prevent.
    pub(crate) names_machine: [u8; machine_name_length],
    /// When it stops being valid, as an absolute moment. Unjudgeable here.
    pub(crate) expires_at: u64,
    /// Over the terms above. Unchecked here.
    pub(crate) signature: [u8; signature_length],
}

/// Why a grant was not honoured.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum refused {
    /// Written for another machine. A stolen token is then useful only on the
    /// machine it names.
    another_machine,
    /// `nobody` cannot be the subject of a grant. A party that can prove
    /// nothing cannot have authority delegated to it, and a channel with no
    /// party is the case this whole model exists to answer.
    nobody_holds_nothing,
    /// Recovery is owner-only. Granting a guest the power to reach a repair
    /// surface is not a narrower version of anything; it is incoherent.
    not_for_this_party,
    /// Nothing in this build can perform the act.
    ///
    /// The capability half of [ADR 0353]'s split, one level up: a grant says
    /// an act is **wanted**, never that anything can **do** it. A grant to
    /// recover does not build a repair surface.
    ///
    /// [ADR 0353]: ../../docs/adr/0353-rules-an-order-and-a-default.md
    act_unsupported,
    /// There is no signature primitive in this kernel.
    signature_unchecked,
    /// There is no wall clock in this kernel to judge an absolute moment
    /// against.
    expiry_unjudgeable,
}

pub(crate) const fn refused_named(why: refused) -> &'static str {
    match why {
        refused::another_machine => "another_machine",
        refused::nobody_holds_nothing => "nobody_holds_nothing",
        refused::not_for_this_party => "not_for_this_party",
        refused::act_unsupported => "act_unsupported",
        refused::signature_unchecked => "signature_unchecked",
        refused::expiry_unjudgeable => "expiry_unjudgeable",
    }
}

/// What this build can actually perform.
///
/// Separate from what a grant permits, and asked separately, for the reason
/// [ADR 0353](../../docs/adr/0353-rules-an-order-and-a-default.md) gives: a
/// rule cannot grant a capability. Here that reads **a grant cannot build the
/// thing it authorises.**
#[derive(Clone, Copy)]
pub(crate) struct can_do {
    pub(crate) recover: bool,
    pub(crate) read_the_firewall: bool,
    pub(crate) set_the_firewall: bool,
}

impl can_do {
    /// What this kernel can do today. There is no repair surface, so a grant
    /// to reach one is refused by capability rather than quietly honoured.
    pub(crate) const fn as_built() -> Self {
        Self {
            recover: false,
            read_the_firewall: true,
            set_the_firewall: true,
        }
    }

    const fn permits(self, what: act) -> bool {
        match what {
            act::recover => self.recover,
            act::read_the_firewall => self.read_the_firewall,
            act::set_the_firewall => self.set_the_firewall,
        }
    }
}

/// Honour a grant, or say why not.
///
/// # The order of the checks
///
/// What can be **decided** is asked before what cannot. If the signature were
/// asked first, every grant would come back `signature_unchecked` and a grant
/// written for somebody else's machine would never be seen for what it is. A
/// refusal that names the real problem is worth more than one that names the
/// first problem.
///
/// It cannot return `Ok` in this kernel. See the note at the top of this file.
pub(crate) fn honour(
    presented: &grant,
    this_machine: &[u8; machine_name_length],
    can: can_do,
) -> Result<act, refused> {
    if &presented.names_machine != this_machine {
        return Err(refused::another_machine);
    }
    if presented.for_party == party::nobody {
        return Err(refused::nobody_holds_nothing);
    }
    if presented.permits == act::recover && presented.for_party != party::owner {
        return Err(refused::not_for_this_party);
    }
    if !can.permits(presented.permits) {
        return Err(refused::act_unsupported);
    }
    // Everything decidable said yes. What is left needs machinery that is not
    // here, and each refuses rather than being assumed.
    if !signature_can_be_checked() {
        return Err(refused::signature_unchecked);
    }
    if !an_absolute_moment_can_be_judged() {
        return Err(refused::expiry_unjudgeable);
    }
    Ok(presented.permits)
}

/// Whether this kernel can check a signature. It cannot.
///
/// A function rather than a constant so that the day a primitive arrives, the
/// change is here and the tests below fail loudly rather than quietly passing.
pub(crate) const fn signature_can_be_checked() -> bool {
    false
}

/// Whether this kernel can judge an absolute moment. It cannot: the clock is
/// monotonic and its timebase does not survive a restart.
pub(crate) const fn an_absolute_moment_can_be_judged() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const this_machine: [u8; machine_name_length] = *b"anomalous-test-machine----------";
    const elsewhere: [u8; machine_name_length] = *b"somebody-elses-machine----------";

    fn a_grant(for_party: party, permits: act) -> grant {
        grant {
            for_party,
            permits,
            names_machine: this_machine,
            expires_at: u64::MAX,
            signature: [0; signature_length],
        }
    }

    #[test]
    fn no_grant_is_honoured_in_this_kernel() {
        // The whole point. A grant that is well formed, for this machine, for
        // the owner, for something this build can do, with an expiry a
        // thousand years away, is STILL refused -- because two of the checks
        // need machinery that does not exist.
        let asked = honour(
            &a_grant(party::owner, act::set_the_firewall),
            &this_machine,
            can_do::as_built(),
        );
        assert_eq!(asked, Err(refused::signature_unchecked));
    }

    #[test]
    fn the_two_unavailable_checks_say_they_are_unavailable() {
        // If either of these ever returns true, the test above fails and
        // somebody has to come and read this file. That is deliberate: a
        // signature primitive arriving does not make an expiry judgeable.
        assert!(!signature_can_be_checked());
        assert!(!an_absolute_moment_can_be_judged());
    }

    #[test]
    fn a_grant_for_another_machine_is_refused_first() {
        // Before the signature, so the refusal names the real problem. A
        // stolen token is useful only on the machine it names, and a run
        // should say so rather than saying "unchecked".
        assert_eq!(
            honour(
                &grant {
                    names_machine: elsewhere,
                    ..a_grant(party::owner, act::set_the_firewall)
                },
                &this_machine,
                can_do::as_built(),
            ),
            Err(refused::another_machine)
        );
    }

    #[test]
    fn nobody_cannot_hold_a_grant() {
        // A party that can prove nothing cannot have authority delegated to
        // it. This is the serial port's case, and the answer to it.
        for what in [act::recover, act::read_the_firewall, act::set_the_firewall] {
            assert_eq!(
                honour(
                    &a_grant(party::nobody, what),
                    &this_machine,
                    can_do::as_built()
                ),
                Err(refused::nobody_holds_nothing),
                "{}",
                act_named(what)
            );
        }
    }

    #[test]
    fn recovery_is_owner_only() {
        for who in [party::agent, party::guest] {
            assert_eq!(
                honour(
                    &a_grant(who, act::recover),
                    &this_machine,
                    can_do::as_built()
                ),
                Err(refused::not_for_this_party),
                "{}",
                party_named(who)
            );
        }
    }

    #[test]
    fn a_grant_cannot_build_the_thing_it_authorises() {
        // ADR 0353's pin, one level up. There is no repair surface in this
        // build, so even the owner's recovery grant is refused by capability.
        assert_eq!(
            honour(
                &a_grant(party::owner, act::recover),
                &this_machine,
                can_do::as_built(),
            ),
            Err(refused::act_unsupported)
        );
        // And it is the capability that refuses it, not the party: given a
        // build that could recover, the owner's grant reaches the checks that
        // are merely unavailable.
        assert_eq!(
            honour(
                &a_grant(party::owner, act::recover),
                &this_machine,
                can_do {
                    recover: true,
                    ..can_do::as_built()
                },
            ),
            Err(refused::signature_unchecked)
        );
    }

    #[test]
    fn nothing_this_build_can_do_is_claimed_falsely() {
        // The one honest claim in `as_built`: there is no repair surface.
        let built = can_do::as_built();
        assert!(!built.recover, "nothing here reaches a repair surface");
        assert!(built.read_the_firewall);
        assert!(built.set_the_firewall);
    }

    #[test]
    fn the_capability_check_is_asked_before_the_unavailable_ones() {
        // So a run says "nothing can do that" rather than "unchecked", which
        // is the difference between a missing feature and a missing primitive.
        let nothing = can_do {
            recover: false,
            read_the_firewall: false,
            set_the_firewall: false,
        };
        assert_eq!(
            honour(
                &a_grant(party::owner, act::read_the_firewall),
                &this_machine,
                nothing
            ),
            Err(refused::act_unsupported)
        );
    }

    #[test]
    fn an_expiry_is_carried_and_not_read() {
        // Carried, because a grant without one would be forever. Not read,
        // because there is nothing here to read it against -- and a check that
        // compared it to a monotonic tick would be comparing an absolute
        // moment to the time since this boot, which is a number that means
        // nothing about whether a grant has expired.
        for moment in [0, 1, u64::MAX] {
            assert_eq!(
                honour(
                    &grant {
                        expires_at: moment,
                        ..a_grant(party::owner, act::set_the_firewall)
                    },
                    &this_machine,
                    can_do::as_built(),
                ),
                Err(refused::signature_unchecked),
                "an expiry of {moment} changed the answer, so something read it"
            );
        }
    }

    #[test]
    fn a_signature_is_carried_and_not_read() {
        for filling in [0x00, 0xff, 0x5a] {
            assert_eq!(
                honour(
                    &grant {
                        signature: [filling; signature_length],
                        ..a_grant(party::owner, act::set_the_firewall)
                    },
                    &this_machine,
                    can_do::as_built(),
                ),
                Err(refused::signature_unchecked),
                "a signature of {filling:#04x} changed the answer, so something read it"
            );
        }
    }

    #[test]
    fn every_refusal_and_name_is_spelled_out() {
        for why in [
            refused::another_machine,
            refused::nobody_holds_nothing,
            refused::not_for_this_party,
            refused::act_unsupported,
            refused::signature_unchecked,
            refused::expiry_unjudgeable,
        ] {
            assert!(!refused_named(why).is_empty());
        }
        for who in [party::owner, party::agent, party::guest, party::nobody] {
            assert!(!party_named(who).is_empty());
        }
        for what in [act::recover, act::read_the_firewall, act::set_the_firewall] {
            assert!(!act_named(what).is_empty());
        }
    }
}
