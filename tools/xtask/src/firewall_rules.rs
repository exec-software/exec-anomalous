//! Turning a run's transcript into the rules a reader can show.
//!
//! # What this is, and what it is not
//!
//! The kernel writes each rule to its serial port ([ADR 0355]). Reading those
//! records off a captured transcript is half a channel: it carries the rules
//! **out**, and nothing goes back in. A reader built on this can show a policy
//! and cannot change one, and it should say so rather than offer controls that
//! do nothing -- so the shape this emits carries `writable: false`.
//!
//! A way in is a separate decision with its own argument. The shell reads a
//! keyboard, not this port, and a serial port that accepted commands would be
//! an unauthenticated way to set a firewall on anything that could reach it.
//! That is not a thing to add as a convenience on the way to a settings pane.
//!
//! [ADR 0355]: ../../../docs/adr/0355-the-rules-as-data.md
//!
//! # A transcript is a history, not a state
//!
//! One run can report its rules more than once -- what it opened with, and
//! what it answered when somebody asked. Those are different moments and the
//! policy may differ between them. So this reports **one reading**, the last
//! one in the transcript, with the default from the record that reading came
//! with, and refuses rather than blending two. A display assembled from the
//! rules of one moment and the default of another is a policy that was never
//! in force.

use crate::json_parser;

/// What one rule record said, kept as text so `null` survives as `null`.
struct reported {
    when: String,
    at: usize,
    allows: bool,
    protocol: String,
    to_port: String,
    from: String,
    from_prefix: String,
}

const rule_event: &str = "bootstrap_shell.firewall.rule";

/// Read a transcript and write the rules as JSON.
pub fn rules_from(transcript: &str) -> Result<String, String> {
    let mut groups: Vec<Vec<reported>> = Vec::new();
    let mut defaults: Vec<(usize, bool)> = Vec::new();
    let mut last_when: Option<String> = None;

    for (position, line) in transcript.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        let event = crate::record_string(&record, "event").unwrap_or_default();

        if event == rule_event {
            let when = crate::record_string(&record, "when")
                .ok_or_else(|| {
                    format!("a `{rule_event}` record did not say which moment it was read at")
                })?
                .to_string();
            // A new group starts whenever the moment changes. Two readings of
            // the same moment in one run would merge, and there is no such
            // transcript today; if one appears the numbers will disagree and
            // this refuses below rather than inventing an order.
            if last_when.as_deref() != Some(when.as_str()) {
                groups.push(Vec::new());
                last_when = Some(when.clone());
            }
            let say = |name: &str| match crate::record_u64(&record, name) {
                Some(number) => number.to_string(),
                None => crate::record_string(&record, name)
                    .map(str::to_string)
                    .unwrap_or_else(|| "null".to_string()),
            };
            let holding = groups.last_mut().expect("a group was just started");
            holding.push(reported {
                when,
                at: crate::record_u64(&record, "at").unwrap_or_default() as usize,
                allows: crate::record_bool(&record, "allows").unwrap_or(false),
                protocol: say("protocol"),
                to_port: say("to_port"),
                from: say("from"),
                from_prefix: say("from_prefix"),
            });
            continue;
        }

        // The default, from either record that carries one.
        if (event == "kernel.network_device.policy" || event == "bootstrap_shell.firewall")
            && let Some(refuses) = crate::record_bool(&record, "default_refuses")
        {
            defaults.push((position, refuses));
        }
        // And a change to it, which is the only thing that can make an earlier
        // reading stale.
        if event == "bootstrap_shell.firewall"
            && crate::record_string(&record, "did") == Some("default")
            && crate::record_bool(&record, "set") == Some(true)
            && let Some(refuses) = crate::record_bool(&record, "refuses")
        {
            defaults.push((position, refuses));
        }
    }

    let Some(reading) = groups.pop() else {
        return Err(format!(
            "the transcript carried no `{rule_event}` records, so it says how \
             many rules were in force and not which"
        ));
    };
    if reading.is_empty() {
        return Err("a reading held no rules at all".to_string());
    }
    // The numbers are the policy: first match wins, so a gap means a rule did
    // not arrive and the ones after it are no longer where the kernel put them.
    for (expected, rule) in reading.iter().enumerate() {
        if rule.at != expected {
            return Err(format!(
                "the rules were numbered {} where {expected} was expected; \
                 first match wins, so the numbers are the policy",
                rule.at
            ));
        }
    }
    let Some((_, refuses)) = defaults.last().copied() else {
        return Err(
            "no record said what happens to what no rule matches. Rules alone \
             are not a policy: the same rules behind a refusing default and an \
             allowing one are different machines"
                .to_string(),
        );
    };

    let mut out = String::from("{\"rules\":[");
    for (at, rule) in reading.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"when\":\"{}\",\"at\":{},\"allows\":{},\"protocol\":{},\"to_port\":{},\"from\":{},\"from_prefix\":{}}}",
            rule.when,
            rule.at,
            rule.allows,
            rule.protocol,
            rule.to_port,
            // `from` is an address, so it is a string where it is anything at
            // all, and bare `null` where it is not.
            if rule.from == "null" {
                "null".to_string()
            } else {
                format!("\"{}\"", rule.from)
            },
            rule.from_prefix,
        ));
    }
    out.push_str(&format!(
        "],\"otherwise\":\"{}\",\"writable\":false}}",
        if refuses { "refuse" } else { "allow" }
    ));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opening() -> String {
        [
            r#"{"schema":1,"event":"kernel.network_device.policy","level":"info","readable":true,"rules_asked_for":2,"rules_held":2,"default_refuses":true}"#,
            r#"{"schema":1,"event":"bootstrap_shell.firewall.rule","level":"info","when":"opening","at":0,"allows":true,"protocol":1,"to_port":null,"from":"10.0.2.0","from_prefix":24}"#,
            r#"{"schema":1,"event":"bootstrap_shell.firewall.rule","level":"info","when":"opening","at":1,"allows":true,"protocol":17,"to_port":68,"from":null,"from_prefix":null}"#,
        ]
        .join("\n")
    }

    #[test]
    fn the_rules_come_out_in_the_shape_a_reader_wants() {
        let out = rules_from(&opening()).expect("the rules");
        assert_eq!(
            out,
            r#"{"rules":[{"when":"opening","at":0,"allows":true,"protocol":1,"to_port":null,"from":"10.0.2.0","from_prefix":24},{"when":"opening","at":1,"allows":true,"protocol":17,"to_port":68,"from":null,"from_prefix":null}],"otherwise":"refuse","writable":false}"#
        );
    }

    #[test]
    fn what_comes_out_says_it_cannot_be_written_to() {
        // Half a channel. A reader offering controls that do nothing is worse
        // than one that offers none.
        assert!(
            rules_from(&opening())
                .expect("the rules")
                .contains(r#""writable":false"#)
        );
    }

    #[test]
    fn null_stays_null_rather_than_becoming_a_zero() {
        // Zero is a real protocol. A reader given 0 for "any" would show a
        // rule narrower than the one in force.
        let out = rules_from(&opening()).expect("the rules");
        assert!(out.contains(r#""to_port":null"#));
        assert!(!out.contains(r#""to_port":0"#));
    }

    #[test]
    fn an_address_comes_out_as_a_string_and_nothing_else_does() {
        let out = rules_from(&opening()).expect("the rules");
        assert!(out.contains(r#""from":"10.0.2.0""#));
        assert!(out.contains(r#""from":null"#));
    }

    #[test]
    fn the_last_reading_is_the_one_reported() {
        // A transcript is a history. The newest reading is the only one that
        // could still be true.
        let later = [
            opening(),
            r#"{"schema":1,"event":"bootstrap_shell.firewall.rule","level":"info","when":"asked","at":0,"allows":false,"protocol":6,"to_port":22,"from":null,"from_prefix":null}"#.to_string(),
            r#"{"schema":1,"event":"bootstrap_shell.firewall","level":"info","sequence":1,"did":"show","rules":1,"room":8,"default_refuses":true}"#.to_string(),
        ]
        .join("\n");
        let out = rules_from(&later).expect("the rules");
        assert!(out.contains(r#""when":"asked""#), "{out}");
        assert!(!out.contains(r#""when":"opening""#), "{out}");
        assert!(out.contains(r#""protocol":6"#), "{out}");
    }

    #[test]
    fn a_later_change_to_the_default_is_the_one_reported() {
        // Otherwise a display pairs this moment's rules with an older default,
        // and shows a policy that was never in force.
        let changed = [
            opening(),
            r#"{"schema":1,"event":"bootstrap_shell.firewall","level":"info","sequence":2,"did":"default","refuses":false,"set":true}"#.to_string(),
        ]
        .join("\n");
        assert!(
            rules_from(&changed)
                .expect("the rules")
                .contains(r#""otherwise":"allow""#)
        );
    }

    #[test]
    fn a_change_that_was_refused_does_not_count() {
        let refused = [
            opening(),
            r#"{"schema":1,"event":"bootstrap_shell.firewall","level":"info","sequence":2,"did":"default","refuses":false,"set":false}"#.to_string(),
        ]
        .join("\n");
        assert!(
            rules_from(&refused)
                .expect("the rules")
                .contains(r#""otherwise":"refuse""#)
        );
    }

    #[test]
    fn a_transcript_with_no_rules_is_refused() {
        let error = rules_from(
            r#"{"schema":1,"event":"kernel.network_device.policy","level":"info","default_refuses":true}"#,
        )
        .unwrap_err();
        assert!(error.contains("and not which"), "{error}");
    }

    #[test]
    fn rules_with_no_default_are_refused() {
        // The same rules behind a refusing default and an allowing one are
        // different machines.
        let bare = opening()
            .lines()
            .filter(|line| !line.contains("network_device.policy"))
            .collect::<Vec<_>>()
            .join("\n");
        let error = rules_from(&bare).unwrap_err();
        assert!(error.contains("Rules alone"), "{error}");
    }

    #[test]
    fn a_gap_in_the_numbers_is_refused() {
        let gapped = opening().replace(r#""when":"opening","at":1"#, r#""when":"opening","at":2"#);
        let error = rules_from(&gapped).unwrap_err();
        assert!(error.contains("the numbers are the policy"), "{error}");
    }

    #[test]
    fn a_rule_that_did_not_say_its_moment_is_refused() {
        let nameless = opening().replace(r#""when":"opening","at":0"#, r#""at":0"#);
        let error = rules_from(&nameless).unwrap_err();
        assert!(error.contains("which moment"), "{error}");
    }

    #[test]
    fn lines_that_are_not_records_are_passed_over() {
        let noisy = format!("boot banner\n\n{}\nnot json at all", opening());
        assert!(rules_from(&noisy).is_ok());
    }
}
