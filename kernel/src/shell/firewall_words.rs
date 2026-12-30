//! Reading a firewall rule from what somebody typed.
//!
//! # Why this refuses so much
//!
//! A rule nobody meant is worse than no rule. The policy this feeds decides
//! what this host accepts off the wire, so a clause that is misread, or
//! silently dropped because it was not understood, leaves a policy in force
//! that **nobody set** -- the same fault as a rule that would not fit, and
//! harder to see.
//!
//! So every word has to be one of the words, every number has to fit, and
//! anything left over at the end is an error rather than a thing ignored.
//!
//! # The grammar
//!
//! ```text
//! firewall                        show what is in force
//! firewall show                   the same
//! firewall allow <match>          add a rule, at the end
//! firewall refuse <match>         add a rule, at the end
//! firewall default allow|refuse   what happens to what no rule matches
//! firewall forget                 take the last rule back off
//!
//! <match> := anything
//!          | <clause> [<clause> ...]
//! <clause> := icmp | udp | tcp
//!           | port <number>
//!           | from <a.b.c.d>[/<bits>]
//! ```
//!
//! `anything` has to be spelled out. A bare `firewall allow` would be the most
//! dangerous rule anybody could write, and the shortest to type by accident;
//! this way the rule that matches everything says so in its own words.

/// What the operator asked for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum asked {
    show,
    forget,
    set_default {
        refuses: bool,
    },
    add {
        allows: bool,
        matching: spoken_match,
    },
}

/// A match as typed, before it reaches the policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct spoken_match {
    pub protocol: Option<u8>,
    pub to_port: Option<u16>,
    pub from: Option<([u8; 4], [u8; 4])>,
}

/// Why a line could not be read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum unread {
    /// A word that is not one of the words.
    unknown_word,
    /// `allow` or `refuse` with nothing after it.
    nothing_to_match,
    /// `port` or `from` with nothing after it.
    clause_unfinished,
    /// A number that is not a number, or does not fit.
    number_unreadable,
    /// An address that is not four numbers, or a prefix over 32.
    address_unreadable,
    /// The same clause twice. Refused rather than taking the last: a line
    /// saying two different things about one field was not understood by
    /// whoever typed it, and guessing which they meant is how a policy ends up
    /// being one nobody set.
    said_twice,
    /// `anything` alongside a clause, which contradicts it.
    anything_and_more,
    /// `default` with neither `allow` nor `refuse`.
    default_unsaid,
}

pub const fn unread_named(why: unread) -> &'static str {
    match why {
        unread::unknown_word => "unknown_word",
        unread::nothing_to_match => "nothing_to_match",
        unread::clause_unfinished => "clause_unfinished",
        unread::number_unreadable => "number_unreadable",
        unread::address_unreadable => "address_unreadable",
        unread::said_twice => "said_twice",
        unread::anything_and_more => "anything_and_more",
        unread::default_unsaid => "default_unsaid",
    }
}

const icmp: u8 = 1;
const tcp: u8 = 6;
const udp: u8 = 17;

/// Read the arguments of a `firewall` line.
pub fn read(arguments: &str) -> Result<asked, unread> {
    let mut words = arguments.split_ascii_whitespace();
    let Some(first) = words.next() else {
        return Ok(asked::show);
    };
    if first.eq_ignore_ascii_case("show") {
        return finished(words).map(|()| asked::show);
    }
    if first.eq_ignore_ascii_case("forget") {
        return finished(words).map(|()| asked::forget);
    }
    if first.eq_ignore_ascii_case("default") {
        let Some(which) = words.next() else {
            return Err(unread::default_unsaid);
        };
        let refuses = if which.eq_ignore_ascii_case("refuse") {
            true
        } else if which.eq_ignore_ascii_case("allow") {
            false
        } else {
            return Err(unread::default_unsaid);
        };
        return finished(words).map(|()| asked::set_default { refuses });
    }
    let allows = if first.eq_ignore_ascii_case("allow") {
        true
    } else if first.eq_ignore_ascii_case("refuse") {
        false
    } else {
        return Err(unread::unknown_word);
    };

    let mut matching = spoken_match::default();
    let mut said_anything = false;
    let mut clauses = 0;
    while let Some(word) = words.next() {
        if word.eq_ignore_ascii_case("anything") {
            if said_anything {
                return Err(unread::said_twice);
            }
            said_anything = true;
            continue;
        }
        if word.eq_ignore_ascii_case("port") {
            if matching.to_port.is_some() {
                return Err(unread::said_twice);
            }
            let Some(number) = words.next() else {
                return Err(unread::clause_unfinished);
            };
            matching.to_port = Some(number.parse().map_err(|_| unread::number_unreadable)?);
            clauses += 1;
            continue;
        }
        if word.eq_ignore_ascii_case("from") {
            if matching.from.is_some() {
                return Err(unread::said_twice);
            }
            let Some(where_from) = words.next() else {
                return Err(unread::clause_unfinished);
            };
            matching.from = Some(an_address(where_from)?);
            clauses += 1;
            continue;
        }
        let protocol = if word.eq_ignore_ascii_case("icmp") {
            icmp
        } else if word.eq_ignore_ascii_case("udp") {
            udp
        } else if word.eq_ignore_ascii_case("tcp") {
            tcp
        } else {
            return Err(unread::unknown_word);
        };
        if matching.protocol.is_some() {
            return Err(unread::said_twice);
        }
        matching.protocol = Some(protocol);
        clauses += 1;
    }

    if said_anything && clauses > 0 {
        return Err(unread::anything_and_more);
    }
    if !said_anything && clauses == 0 {
        return Err(unread::nothing_to_match);
    }
    Ok(asked::add { allows, matching })
}

/// Refuse anything left over. A trailing word nobody read is a clause nobody
/// applied, which is the quietest way to end up with the wrong policy.
fn finished<'a>(mut words: impl Iterator<Item = &'a str>) -> Result<(), unread> {
    match words.next() {
        Some(_) => Err(unread::unknown_word),
        None => Ok(()),
    }
}

/// `a.b.c.d` or `a.b.c.d/bits`, as an address and the mask to compare under.
fn an_address(word: &str) -> Result<([u8; 4], [u8; 4]), unread> {
    let (address, prefix) = match word.split_once('/') {
        Some((address, bits)) => {
            let bits: u32 = bits.parse().map_err(|_| unread::address_unreadable)?;
            if bits > 32 {
                return Err(unread::address_unreadable);
            }
            (address, bits)
        }
        None => (word, 32),
    };

    let mut octets = [0u8; 4];
    let mut counted = 0;
    for piece in address.split('.') {
        if counted == 4 {
            return Err(unread::address_unreadable);
        }
        octets[counted] = piece.parse().map_err(|_| unread::address_unreadable)?;
        counted += 1;
    }
    if counted != 4 {
        return Err(unread::address_unreadable);
    }

    // A prefix of 0 is a mask of zero, which matches everything. Written out
    // rather than shifted, because `!0u32 << 32` is undefined and a prefix of
    // 32 is the common case.
    let mask = if prefix == 0 {
        0u32
    } else {
        u32::MAX << (32 - prefix)
    };
    Ok((octets, mask.to_be_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_at_all_shows_what_is_in_force() {
        assert_eq!(read(""), Ok(asked::show));
        assert_eq!(read("   "), Ok(asked::show));
        assert_eq!(read("show"), Ok(asked::show));
    }

    #[test]
    fn a_protocol_on_its_own_is_a_rule() {
        assert_eq!(
            read("allow icmp"),
            Ok(asked::add {
                allows: true,
                matching: spoken_match {
                    protocol: Some(icmp),
                    ..spoken_match::default()
                }
            })
        );
    }

    #[test]
    fn a_port_and_a_protocol_together() {
        assert_eq!(
            read("refuse udp port 9999"),
            Ok(asked::add {
                allows: false,
                matching: spoken_match {
                    protocol: Some(udp),
                    to_port: Some(9999),
                    from: None,
                }
            })
        );
    }

    #[test]
    fn a_source_with_a_prefix_becomes_an_address_and_a_mask() {
        assert_eq!(
            read("allow icmp from 10.0.2.0/24"),
            Ok(asked::add {
                allows: true,
                matching: spoken_match {
                    protocol: Some(icmp),
                    to_port: None,
                    from: Some(([10, 0, 2, 0], [255, 255, 255, 0])),
                }
            })
        );
    }

    #[test]
    fn a_source_with_no_prefix_is_that_host_alone() {
        let Ok(asked::add { matching, .. }) = read("allow udp from 10.0.2.2") else {
            panic!("a rule");
        };
        assert_eq!(matching.from, Some(([10, 0, 2, 2], [255, 255, 255, 255])));
    }

    #[test]
    fn a_prefix_of_zero_matches_every_sender() {
        // And is written out rather than shifted, because `!0u32 << 32` is
        // undefined.
        let Ok(asked::add { matching, .. }) = read("allow udp from 0.0.0.0/0") else {
            panic!("a rule");
        };
        assert_eq!(matching.from, Some(([0, 0, 0, 0], [0, 0, 0, 0])));
    }

    #[test]
    fn the_words_are_case_insensitive() {
        assert_eq!(read("ALLOW ICMP"), read("allow icmp"));
        assert_eq!(read("Refuse Udp Port 68"), read("refuse udp port 68"));
    }

    #[test]
    fn the_rule_that_matches_everything_has_to_say_so() {
        // A bare `firewall allow` is the most dangerous rule anybody could
        // write and the shortest to type by accident.
        assert_eq!(read("allow"), Err(unread::nothing_to_match));
        assert_eq!(
            read("allow anything"),
            Ok(asked::add {
                allows: true,
                matching: spoken_match::default()
            })
        );
    }

    #[test]
    fn anything_alongside_a_clause_is_refused() {
        // The two contradict each other and there is no reading of the line
        // that is obviously what was meant.
        assert_eq!(read("allow anything udp"), Err(unread::anything_and_more));
        assert_eq!(read("allow udp anything"), Err(unread::anything_and_more));
    }

    #[test]
    fn the_same_clause_twice_is_refused_rather_than_taking_the_last() {
        // A line saying two different things about one field was not
        // understood by whoever typed it.
        assert_eq!(read("allow udp tcp"), Err(unread::said_twice));
        assert_eq!(read("allow udp port 1 port 2"), Err(unread::said_twice));
        assert_eq!(
            read("allow udp from 10.0.0.1 from 10.0.0.2"),
            Err(unread::said_twice)
        );
    }

    #[test]
    fn an_unfinished_clause_is_refused() {
        assert_eq!(read("allow udp port"), Err(unread::clause_unfinished));
        assert_eq!(read("allow udp from"), Err(unread::clause_unfinished));
    }

    #[test]
    fn a_number_that_does_not_fit_is_refused() {
        assert_eq!(read("allow udp port 70000"), Err(unread::number_unreadable));
        assert_eq!(read("allow udp port -1"), Err(unread::number_unreadable));
        assert_eq!(read("allow udp port http"), Err(unread::number_unreadable));
    }

    #[test]
    fn an_address_that_is_not_four_numbers_is_refused() {
        assert_eq!(
            read("allow udp from 10.0.2"),
            Err(unread::address_unreadable)
        );
        assert_eq!(
            read("allow udp from 10.0.2.1.5"),
            Err(unread::address_unreadable)
        );
        assert_eq!(
            read("allow udp from 10.0.2.300"),
            Err(unread::address_unreadable)
        );
        assert_eq!(
            read("allow udp from 10.0.2.0/33"),
            Err(unread::address_unreadable)
        );
    }

    #[test]
    fn a_word_that_is_not_one_of_the_words_is_refused() {
        assert_eq!(read("permit icmp"), Err(unread::unknown_word));
        assert_eq!(read("allow sctp"), Err(unread::unknown_word));
    }

    #[test]
    fn a_trailing_word_is_refused_rather_than_ignored() {
        // A word nobody read is a clause nobody applied, which is the quietest
        // way to end up with the wrong policy.
        assert_eq!(read("show please"), Err(unread::unknown_word));
        assert_eq!(read("forget now"), Err(unread::unknown_word));
        assert_eq!(read("default refuse please"), Err(unread::unknown_word));
    }

    #[test]
    fn the_default_can_be_set_either_way() {
        assert_eq!(
            read("default refuse"),
            Ok(asked::set_default { refuses: true })
        );
        assert_eq!(
            read("default allow"),
            Ok(asked::set_default { refuses: false })
        );
        assert_eq!(read("default"), Err(unread::default_unsaid));
        assert_eq!(read("default maybe"), Err(unread::default_unsaid));
    }

    #[test]
    fn forgetting_the_last_rule_is_asked_for_plainly() {
        assert_eq!(read("forget"), Ok(asked::forget));
    }

    #[test]
    fn every_refusal_is_named() {
        for why in [
            unread::unknown_word,
            unread::nothing_to_match,
            unread::clause_unfinished,
            unread::number_unreadable,
            unread::address_unreadable,
            unread::said_twice,
            unread::anything_and_more,
            unread::default_unsaid,
        ] {
            assert!(!unread_named(why).is_empty());
        }
    }
}
