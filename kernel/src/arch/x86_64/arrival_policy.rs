//! The rules an arrival is judged against: a firewall's policy.
//!
//! # What a rule can and cannot do
//!
//! A rule says whether this host **wants** a packet. It does not say whether
//! this host can **do anything with** one. Those are different questions and
//! both have to be answered yes:
//!
//! - A rule allowing TCP does not make TCP work. Nothing here handles it, so
//!   such a packet is still refused — by capability, not by policy.
//! - A rule refusing the address server's port does stop a lease being
//!   renewed, because that question is the policy's to answer.
//!
//! **A firewall rule cannot grant a capability.** Keeping the two checks apart
//! is what stops a permissive policy reading as support for a protocol that
//! has none, which is the shape of the worst thing a filter can claim.
//!
//! # Order, and the default
//!
//! First match wins, and what matches nothing falls to the default. Order is
//! the whole substance of a policy: the same rules in a different order are a
//! different policy, and a table where order did not matter would not be one.
//!
//! The default is **refuse**. It is settable, because a default nobody can set
//! is not a default but a decision made elsewhere, and a run that cannot vary
//! it cannot show it is read at all.

use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// How many rules there is room for.
///
/// Eight. Small enough that the order is readable by whoever sets it, and this
/// host has one port and two protocols to say anything about.
pub(in crate::arch) const rules_at_once: usize = 8;

/// What a rule, or the default, says to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::arch) enum verdict {
    allow,
    refuse,
}

/// What a packet has to look like for a rule to apply to it.
///
/// Every field is an `Option`, and `None` means "any". A rule of all `None`s
/// matches everything, which is how a default is written as a rule when
/// somebody wants one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::arch) struct matching {
    pub(in crate::arch) protocol: Option<u8>,
    /// The port addressed, for a protocol that has ports. A rule naming a port
    /// never matches a protocol without them: a port is not a thing an ICMP
    /// packet has, so "any protocol, port 68" would otherwise quietly match
    /// every control message.
    pub(in crate::arch) to_port: Option<u16>,
    /// A source address and the mask to compare it under.
    pub(in crate::arch) from: Option<([u8; 4], [u8; 4])>,
}

impl matching {
    pub(in crate::arch) const fn anything() -> Self {
        Self {
            protocol: None,
            to_port: None,
            from: None,
        }
    }
}

/// One rule: what to match, and what to do about it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::arch) struct rule {
    pub(in crate::arch) does: verdict,
    pub(in crate::arch) to: matching,
}

/// What a packet looked like, as the gate read it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::arch) struct arriving {
    pub(in crate::arch) protocol: u8,
    /// `None` for a protocol with no ports.
    pub(in crate::arch) to_port: Option<u16>,
    pub(in crate::arch) from: [u8; 4],
}

/// The rules, in order.
pub(in crate::arch) struct policy {
    rules: [Option<rule>; rules_at_once],
    held: usize,
    otherwise: verdict,
}

impl policy {
    pub(in crate::arch) const fn new() -> Self {
        Self {
            rules: [None; rules_at_once],
            held: 0,
            otherwise: verdict::refuse,
        }
    }

    /// Add a rule at the end. Refused when there is no room.
    pub(in crate::arch) fn add(&mut self, does: verdict, to: matching) -> bool {
        if self.held >= rules_at_once {
            return false;
        }
        self.rules[self.held] = Some(rule { does, to });
        self.held += 1;
        true
    }

    /// The rule at one position, for a caller that wants to show them.
    pub(in crate::arch) fn rule_at(&self, at: usize) -> Option<rule> {
        if at >= self.held {
            return None;
        }
        self.rules[at]
    }

    /// Take the last rule back off.
    ///
    /// For a probe that installs a rule, uses it, and leaves the policy as it
    /// found it. Not a general edit: there is no way to remove a rule from the
    /// middle, because doing so renumbers every rule after it and the numbers
    /// are what a run reports to say which rule decided.
    pub(in crate::arch) fn forget_the_last(&mut self) -> bool {
        if self.held == 0 {
            return false;
        }
        self.held -= 1;
        self.rules[self.held] = None;
        true
    }

    /// What to do with anything no rule matches.
    pub(in crate::arch) fn otherwise_do(&mut self, does: verdict) {
        self.otherwise = does;
    }

    pub(in crate::arch) fn held(&self) -> usize {
        self.held
    }

    pub(in crate::arch) fn default_is(&self) -> verdict {
        self.otherwise
    }

    /// Judge a packet. Returns the verdict and which rule gave it, if any.
    ///
    /// **First match wins.** The index comes back so that a run can say which
    /// rule decided, which is the only way to tell a policy that works from
    /// one whose rules happen to agree.
    pub(in crate::arch) fn says(&self, about: arriving) -> (verdict, Option<usize>) {
        for (at, held) in self.rules.iter().enumerate() {
            let Some(held) = held else { continue };
            if applies(&held.to, &about) {
                return (held.does, Some(at));
            }
        }
        (self.otherwise, None)
    }
}

/// Whether one rule's match covers one packet.
fn applies(to: &matching, about: &arriving) -> bool {
    if let Some(protocol) = to.protocol
        && protocol != about.protocol
    {
        return false;
    }
    if let Some(port) = to.to_port {
        // A rule naming a port never matches a protocol without them.
        match about.to_port {
            Some(arrived) if arrived == port => {}
            _ => return false,
        }
    }
    if let Some((address, mask)) = to.from {
        for byte in 0..4 {
            if about.from[byte] & mask[byte] != address[byte] & mask[byte] {
                return false;
            }
        }
    }
    true
}

static refused_by_a_rule: AtomicU32 = AtomicU32::new(0);
static refused_by_default: AtomicU32 = AtomicU32::new(0);
static allowed_by_a_rule: AtomicU32 = AtomicU32::new(0);
static last_rule: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Count what a verdict was, and which rule gave it.
pub(in crate::arch) fn counted(does: verdict, by: Option<usize>) {
    match (does, by) {
        (verdict::allow, Some(_)) => {
            allowed_by_a_rule.fetch_add(1, Ordering::Relaxed);
        }
        (verdict::refuse, Some(_)) => {
            refused_by_a_rule.fetch_add(1, Ordering::Relaxed);
        }
        (verdict::refuse, None) => {
            refused_by_default.fetch_add(1, Ordering::Relaxed);
        }
        // Allowed by the default. Counted nowhere on purpose: a default of
        // allow is the one configuration in which this whole table decides
        // nothing, and a counter saying "allowed" would read as though it had.
        (verdict::allow, None) => {}
    }
    last_rule.store(by.unwrap_or(usize::MAX), Ordering::Relaxed);
}

#[cfg(feature = "network_idle_probe")]
pub(in crate::arch) fn allowed_by_rule() -> u32 {
    allowed_by_a_rule.load(Ordering::Relaxed)
}

#[cfg(feature = "network_idle_probe")]
pub(in crate::arch) fn refused_by_rule() -> u32 {
    refused_by_a_rule.load(Ordering::Relaxed)
}

#[cfg(feature = "network_idle_probe")]
pub(in crate::arch) fn refused_by_the_default() -> u32 {
    refused_by_default.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const icmp: u8 = 1;
    const udp: u8 = 17;
    const tcp: u8 = 6;
    const here: [u8; 4] = [10, 0, 2, 3];
    const far: [u8; 4] = [192, 168, 1, 1];
    const this_segment: ([u8; 4], [u8; 4]) = ([10, 0, 2, 0], [255, 255, 255, 0]);

    fn packet(protocol: u8, to_port: Option<u16>, from: [u8; 4]) -> arriving {
        arriving {
            protocol,
            to_port,
            from,
        }
    }

    #[test]
    fn an_empty_policy_refuses_everything() {
        // The default, and the point of it: a packet is allowed because a rule
        // allows it, not because no rule objected.
        let empty = policy::new();
        assert_eq!(
            empty.says(packet(icmp, None, here)),
            (verdict::refuse, None)
        );
        assert_eq!(empty.default_is(), verdict::refuse);
    }

    #[test]
    fn a_rule_that_matches_decides_and_says_which_it_was() {
        let mut set = policy::new();
        assert!(set.add(
            verdict::allow,
            matching {
                protocol: Some(icmp),
                ..matching::anything()
            }
        ));
        assert_eq!(
            set.says(packet(icmp, None, here)),
            (verdict::allow, Some(0))
        );
        assert_eq!(
            set.says(packet(udp, Some(68), here)),
            (verdict::refuse, None)
        );
    }

    #[test]
    fn the_first_matching_rule_wins() {
        // Order is the whole substance of a policy.
        let mut set = policy::new();
        set.add(
            verdict::refuse,
            matching {
                protocol: Some(udp),
                to_port: Some(68),
                ..matching::anything()
            },
        );
        set.add(
            verdict::allow,
            matching {
                protocol: Some(udp),
                ..matching::anything()
            },
        );
        assert_eq!(
            set.says(packet(udp, Some(68), here)),
            (verdict::refuse, Some(0)),
            "the narrower rule is first and wins"
        );
        assert_eq!(
            set.says(packet(udp, Some(53), here)),
            (verdict::allow, Some(1))
        );
    }

    #[test]
    fn the_same_rules_in_the_other_order_are_a_different_policy() {
        // If this were not so, the table would not be a policy at all.
        let mut narrow_first = policy::new();
        narrow_first.add(
            verdict::refuse,
            matching {
                protocol: Some(udp),
                to_port: Some(68),
                ..matching::anything()
            },
        );
        narrow_first.add(
            verdict::allow,
            matching {
                protocol: Some(udp),
                ..matching::anything()
            },
        );

        let mut wide_first = policy::new();
        wide_first.add(
            verdict::allow,
            matching {
                protocol: Some(udp),
                ..matching::anything()
            },
        );
        wide_first.add(
            verdict::refuse,
            matching {
                protocol: Some(udp),
                to_port: Some(68),
                ..matching::anything()
            },
        );

        let about = packet(udp, Some(68), here);
        assert_eq!(narrow_first.says(about).0, verdict::refuse);
        assert_eq!(wide_first.says(about).0, verdict::allow);
    }

    #[test]
    fn a_source_is_matched_under_its_mask() {
        let mut set = policy::new();
        set.add(
            verdict::allow,
            matching {
                protocol: Some(icmp),
                to_port: None,
                from: Some(this_segment),
            },
        );
        assert_eq!(
            set.says(packet(icmp, None, here)),
            (verdict::allow, Some(0))
        );
        assert_eq!(
            set.says(packet(icmp, None, far)),
            (verdict::refuse, None),
            "outside the mask, so no rule matches and the default decides"
        );
    }

    #[test]
    fn a_rule_naming_a_port_never_matches_a_protocol_without_them() {
        // Otherwise "any protocol, port 68" would quietly match every control
        // message, a port being a thing an ICMP packet does not have.
        let mut set = policy::new();
        set.add(
            verdict::allow,
            matching {
                protocol: None,
                to_port: Some(68),
                from: None,
            },
        );
        assert_eq!(set.says(packet(icmp, None, here)), (verdict::refuse, None));
        assert_eq!(
            set.says(packet(udp, Some(68), here)),
            (verdict::allow, Some(0))
        );
    }

    #[test]
    fn a_rule_of_all_anys_matches_everything() {
        let mut set = policy::new();
        set.add(verdict::allow, matching::anything());
        assert_eq!(set.says(packet(tcp, None, far)), (verdict::allow, Some(0)));
    }

    #[test]
    fn the_default_can_be_set_and_is_then_what_decides() {
        // A default nobody can set is not a default but a decision made
        // elsewhere.
        let mut set = policy::new();
        set.otherwise_do(verdict::allow);
        assert_eq!(set.says(packet(tcp, None, far)), (verdict::allow, None));
        set.otherwise_do(verdict::refuse);
        assert_eq!(set.says(packet(tcp, None, far)), (verdict::refuse, None));
    }

    #[test]
    fn a_full_table_refuses_another_rule_rather_than_dropping_one() {
        // A rule silently dropped is a policy that is not the one anybody set.
        let mut set = policy::new();
        for _ in 0..rules_at_once {
            assert!(set.add(verdict::allow, matching::anything()));
        }
        assert_eq!(set.held(), rules_at_once);
        assert!(!set.add(verdict::refuse, matching::anything()), "no room");
        assert_eq!(set.held(), rules_at_once);
    }

    #[test]
    fn a_rule_cannot_be_written_that_grants_a_capability() {
        // Pinned because it is the worst thing a filter could claim. This
        // table says whether a packet is WANTED. Whether anything here can act
        // on one is the gate's other question, and `says` has no way to answer
        // it -- there is no field here that could.
        let mut set = policy::new();
        set.add(
            verdict::allow,
            matching {
                protocol: Some(tcp),
                ..matching::anything()
            },
        );
        assert_eq!(set.says(packet(tcp, None, here)), (verdict::allow, Some(0)));
        // And that is all it says. The gate refuses it regardless, which the
        // gate's own tests hold.
    }

    #[test]
    fn the_last_rule_can_be_taken_back_off() {
        let mut set = policy::new();
        set.add(verdict::allow, matching::anything());
        set.add(
            verdict::refuse,
            matching {
                protocol: Some(udp),
                ..matching::anything()
            },
        );
        assert_eq!(set.held(), 2);
        assert!(set.forget_the_last());
        assert_eq!(set.held(), 1);
        assert_eq!(
            set.says(packet(udp, Some(68), here)),
            (verdict::allow, Some(0)),
            "the rule that was taken off decides nothing"
        );
    }

    #[test]
    fn taking_a_rule_off_an_empty_policy_is_refused() {
        let mut set = policy::new();
        assert!(!set.forget_the_last());
        assert_eq!(set.held(), 0);
    }

    #[test]
    fn a_rule_added_after_one_is_taken_off_reuses_the_number() {
        // The numbers a run reports are positions, so this has to be true or a
        // reported rule index would mean different things at different times.
        let mut set = policy::new();
        set.add(verdict::allow, matching::anything());
        set.forget_the_last();
        set.add(
            verdict::refuse,
            matching {
                protocol: Some(tcp),
                ..matching::anything()
            },
        );
        assert_eq!(
            set.says(packet(tcp, None, here)),
            (verdict::refuse, Some(0))
        );
    }
}
