//! Boot a plain kernel next to a network device and read what it says.
//!
//! Not the probe. The probe is built with a feature, brings a device up
//! itself, and reports every step of it; this boots the image this repository
//! ships, with nothing turned on, and checks the one line the kernel writes
//! about the device it opened with its own memory.
//!
//! That distinction is the whole point of the check. "The kernel can open a
//! device" and "a build with the probe's feature can open a device" are
//! different claims, and only the second was ever measured before.

use crate::json_parser;

/// The record a plain kernel writes about its network device.
pub(super) const event: &str = "kernel.network_device";

/// The record it writes about speaking to the device it kept.
pub(super) const speech_event: &str = "kernel.network_device.speech";

pub(super) const absent_device: &str = r#"{"schema":1,"event":"kernel.network_device","level":"info","opened":false,"refusal":"absent","mac":"00:00:00:00:00:00","buffers":0,"kept":false}"#;
const absent_armed: &str = r#"{"schema":1,"event":"kernel.network_device.armed","level":"info","published":false,"line":255,"unmasked":false,"serviced":0,"unreadable":0,"last_signal":0,"pin_asserted":false,"still_unmasked":false}"#;
const absent_question: &str = r#"{"schema":1,"event":"kernel.network_device.question","level":"info","asked":false,"why_unasked":"no_address_of_ours","frames":0,"answered":false,"holder_matches_what_we_knew":false,"polls":0}"#;
const absent_renewal: &str = r#"{"schema":1,"event":"kernel.network_device.renewal","level":"info","lease_seconds":0,"lease_named":false,"moment_is_known":false,"moment":0,"asked":false,"to_a_known_server":false,"refusal":"no_address_of_ours","acknowledged":false,"granted_again_for":0,"polls":0,"renewals":0}"#;
const absent_clock: &str = r#"{"schema":1,"event":"kernel.network_device.clock","level":"info","reading_available":true,"refused_before_arming":false,"refusals":0,"grants":2,"before":0,"after":1,"advanced":true,"reads":1,"ticks_a_second":99}"#;
const absent_expiry: &str = r#"{"schema":1,"event":"kernel.network_device.expiry","level":"info","reading_available":true,"held_with_a_time":true,"waiting_before":1,"unknown_time_before":0,"longest_wait_before":0,"swept_early":0,"waited_ticks":101,"reads":1,"swept":1,"waiting_after":0,"longest_wait_after":0,"waits_for":100}"#;

#[cfg(test)]
pub(super) const absent_interrupt_records: [&str; 5] = [
    absent_armed,
    absent_question,
    absent_clock,
    absent_expiry,
    absent_renewal,
];

pub(super) fn verify_absent_device(line: &str) -> Result<(), String> {
    let expected = json_parser::new(absent_device).parse_record()?;
    if json_parser::new(line).parse_record()? != expected {
        return Err("expected the kernel to report no network device".into());
    }
    Ok(())
}

pub(super) fn verify_absent_interrupt_records(lines: &[&str]) -> Result<(), String> {
    let [armed, question, clock, expiry, renewal] = lines else {
        return Err("expected five network interrupt diagnostics".into());
    };
    for (line, expected) in [
        (armed, absent_armed),
        (question, absent_question),
        (renewal, absent_renewal),
    ] {
        if json_parser::new(line).parse_record()? != json_parser::new(expected).parse_record()? {
            return Err("unexpected network activity without a device".into());
        }
    }
    let mut clock = json_parser::new(clock).parse_record()?;
    let mut expiry = json_parser::new(expiry).parse_record()?;
    let expected_clock = json_parser::new(absent_clock).parse_record()?;
    let expected_expiry = json_parser::new(absent_expiry).parse_record()?;
    let clock_reads = crate::required_number(&clock, clock_event, "reads")?;
    let grants = crate::required_number(&clock, clock_event, "grants")?;
    let before = crate::required_number(&clock, clock_event, "before")?;
    let after = crate::required_number(&clock, clock_event, "after")?;
    let expiry_reads = crate::required_number(&expiry, expiry_event, "reads")?;
    let waited = crate::required_number(&expiry, expiry_event, "waited_ticks")?;
    if clock_reads == 0
        || clock_reads.checked_add(1) != Some(grants)
        || after <= before
        || expiry_reads == 0
        || waited <= 100
    {
        return Err("invalid clock and expiry evidence without a device".into());
    }
    for field in ["reads", "grants", "before", "after"] {
        clock.insert(field.into(), expected_clock[field].clone());
    }
    for field in ["reads", "waited_ticks"] {
        expiry.insert(field.into(), expected_expiry[field].clone());
    }
    if clock != expected_clock || expiry != expected_expiry {
        return Err("unexpected network clock diagnostics without a device".into());
    }
    Ok(())
}

/// Check the line, and say what it proves.
pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            // A plain boot writes lines this check has no opinion about, and
            // one of them failing to parse is not this check's business.
            continue;
        };
        let Some(found) = crate::record_string(&record, "event") else {
            continue;
        };
        if found != event {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!(
            "the kernel never reported `{event}`. A plain build brings the \
             device up outside any feature, so the absence of this line means \
             the call was compiled out, not that no device was found"
        ));
    };

    let refusal = crate::record_string(&record, "refusal").unwrap_or_default();
    let opened = crate::record_bool(&record, "opened")
        .ok_or_else(|| format!("`{event}` carried no `opened`, so nothing it says can be read"))?;
    if !opened {
        return Err(format!(
            "the kernel did not open the network device: it refused with \
             `{refusal}`. When this run attaches one, a refusal is the \
             kernel's answer about a device that is there"
        ));
    }
    if !refusal.is_empty() {
        return Err(format!(
            "the kernel reported a device *and* the refusal `{refusal}`, \
             which cannot both be true of one attempt"
        ));
    }

    let mac = crate::record_string(&record, "mac").unwrap_or_default();
    if mac.len() != 17 || mac.split(':').count() != 6 {
        return Err(format!("`mac` is not six octets: {mac:?}"));
    }
    if mac == "00:00:00:00:00:00" {
        return Err(
            "the device published no address. An opened device that names \
             itself as nothing was not read, it was assumed"
                .to_string(),
        );
    }
    // The device chooses its own address and this check does not know which,
    // so what is asserted is that one was read: the first octet of a unicast
    // address has its low bit clear, and a device that handed back zeroes or
    // a multicast address was not read correctly.
    let first = u8::from_str_radix(&mac[..2], 16)
        .map_err(|_| format!("`mac` does not begin with an octet: {mac:?}"))?;
    if first & 1 != 0 {
        return Err(format!(
            "the device's address {mac} is a multicast address, which no \
             device has: the bytes were read wrong"
        ));
    }

    let buffers = crate::record_u64(&record, "buffers")
        .ok_or_else(|| format!("`{event}` carried no `buffers`"))?;
    if buffers == 0 {
        return Err(
            "the device was opened with no buffers to receive into, which is \
             an open device that cannot be spoken to"
                .to_string(),
        );
    }

    if !crate::record_bool(&record, "kept").unwrap_or(false) {
        return Err(
            "the kernel opened the device and did not keep it. An opened \
             device that is dropped reads exactly like one that was kept, \
             right up until something tries to send"
                .to_string(),
        );
    }
    verify_speech(transcript, mac)?;

    println!(
        "A plain kernel opened the network device at {mac} with {} receive \
         buffer(s), taking frames from its own published allocator. The only \
         feature built in is the exit harness that lets the kernel stop so this \
         transcript can be read; the network path is the shipped one.",
        buffers
    );
    Ok(())
}

/// Check that something other than the opener reached the device.
///
/// This is the line the brick exists for. Opening a device and keeping it are
/// different claims, and the difference only shows when a later call borrows
/// it and the segment answers.
/// The kernel's own event name for asking the segment a question.
const question_event: &str = "kernel.network_device.question";

/// Whether this host can ask who holds an address.
///
/// Before this, `neighbours::ask` **recorded** a question -- it set a field --
/// and nothing in the kernel ever put one on the wire. A packet was held for
/// an answer to a question that was never asked, and waited out its welcome
/// for want of anyone having been told it was wanted.
///
/// The question that goes out for a held packet is addressed to nothing on
/// this segment, so it proves a frame left and nothing about whether the frame
/// is a question anybody can read. **An answer coming back is the only
/// evidence of that**: our own reader agreeing with our own writer proves the
/// two agree, not that either is right.
fn verify_question(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(question_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{question_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!("the transcript carried no `{question_event}`"));
    };
    let count = |name: &str| crate::record_u64(&record, name).unwrap_or_default();
    let yes = |name: &str| crate::record_bool(&record, name).unwrap_or(false);

    if !yes("asked") {
        return Err(format!(
            "no question went out: {}. This host cannot ask who holds an \
             address, so a packet held for one waits out its welcome for a \
             question nobody was ever told",
            crate::record_string(&record, "why_unasked").unwrap_or("for no stated reason")
        ));
    }
    if count("frames") == 0 {
        return Err(format!(
            "a question went out and nothing came back in {} poll(s). Either \
             the frame is not a question anything can read, or it never \
             reached the segment",
            count("polls")
        ));
    }
    if !yes("answered") {
        return Err(
            "something came back but it was not an answer naming the address \
             asked about. A frame leaving is not a question: this is what a \
             malformed one looks like"
                .to_string(),
        );
    }

    // The strongest check available here. The answer is compared against a
    // hardware address this host learned a wholly different way -- through
    // DHCP, before any of this -- so agreement is between two independent
    // sources rather than between our writer and our reader.
    if !yes("holder_matches_what_we_knew") {
        return Err(
            "the answer named a different holder than the table already held. \
             The table learned it through DHCP, so these are two independent \
             sources and they disagree"
                .to_string(),
        );
    }

    println!(
        "This host can ask who holds an address: a question went to every \
         station on the segment, and {} frame(s) came back in {} poll(s) -- one \
         of them an answer naming the gateway, whose hardware address matches \
         what this host had already learned through DHCP, a wholly different \
         way. An answer is the only evidence the question is well formed; our \
         own reader agreeing with our own writer would prove only that the two \
         agree.",
        count("frames"),
        count("polls")
    );
    Ok(())
}

/// The kernel's own event name for whether a clock is running.
const renewal_event: &str = "kernel.network_device.renewal";

/// Check what came of asking to keep this host's address.
///
/// # What this can and cannot check
///
/// A control established that **this segment's server acknowledges a
/// claim-shaped message just as readily as a renewal-shaped one**. So an
/// acknowledgement here is evidence that the request went out and was
/// accepted, and it is *not* evidence that the request was shaped like a
/// renewal. That part is held by the host tests in `dynamic_address`, and
/// nothing a run can see would notice if it broke.
fn verify_renewal(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(renewal_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{renewal_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!("the transcript carried no `{renewal_event}`"));
    };
    let count = |name: &str| crate::record_u64(&record, name).unwrap_or_default();
    let yes = |name: &str| crate::record_bool(&record, name).unwrap_or(false);

    if !yes("lease_named") {
        return Err(
            "the server named no lease. Until this was read an address was held as              though it were this host's for ever, and the server is free to give it              away when the lease it did grant runs out"
                .to_string(),
        );
    }
    if count("lease_seconds") == 0 {
        return Err(
            "the lease reads as zero seconds while the server is said to have named              one. A lease of no length and a lease nobody named are different things              and this cannot be both"
                .to_string(),
        );
    }
    if !yes("asked") {
        return Err(format!(
            "no renewal went out: {}. The lease will run out and the address will              go to somebody else",
            crate::record_string(&record, "refusal").unwrap_or("for no stated reason")
        ));
    }
    if !yes("to_a_known_server") {
        return Err(
            "the renewal did not go to a known server. A renewing client sends to              the server it already knows, and this one did not know it"
                .to_string(),
        );
    }
    if !yes("acknowledged") {
        return Err(format!(
            "the server did not acknowledge the renewal after {} poll(s): {}. The              message this host would send when the lease falls due is one the server              will not answer",
            count("polls"),
            crate::record_string(&record, "refusal").unwrap_or("for no stated reason")
        ));
    }
    if count("granted_again_for") == 0 {
        return Err(
            "the renewal was acknowledged but granted no lease. An acknowledgement              that names no length leaves this host holding an address with no              knowable end"
                .to_string(),
        );
    }
    if count("renewals") == 0 {
        return Err(
            "a renewal is reported as sent and acknowledged, but the count of              renewals is zero. The counter and the send path disagree, and the              counter is what the idle loop's report is built on"
                .to_string(),
        );
    }
    // The moment is NOT knowable here and that is the honest answer: the lease
    // is taken before the timer is armed, so there is no reading to time it
    // from. A `true` would mean something timed it against a clock that reads
    // nothing, which is the bug 0345 exists to prevent.
    if yes("moment_is_known") && count("moment") == 0 {
        return Err(
            "the moment to renew is called knowable and is zero. Zero is a real              tick, so this would renew at once and go on renewing"
                .to_string(),
        );
    }
    Ok(())
}

const clock_event: &str = "kernel.network_device.clock";

/// Whether a clock is running where the network stack can see it.
///
/// Two things are owed one and neither can be built without this answer: a
/// lease that is never renewed and a held packet that never expires. Every
/// reader of this clock until now ran inside an interrupt gate, where its
/// exclusion contract is already met; the network stack is the first that does
/// not, so the question is both "does it tick" and "can anything out here read
/// it".
fn verify_clock(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(clock_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{clock_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!("the transcript carried no `{clock_event}`"));
    };
    let count = |name: &str| crate::record_u64(&record, name).unwrap_or_default();
    let yes = |name: &str| crate::record_bool(&record, name).unwrap_or(false);

    if !yes("reading_available") {
        return Err(
            "no clock reading could be taken at all, so nothing that needs to \
             expire or be renewed can be built"
                .to_string(),
        );
    }

    // The control. A reader that always answers cannot tell "the clock stands
    // at zero" from "there is no clock", and the second is the truth during
    // network bring-up. Refusals are counted, so this is a path the run takes
    // rather than one that is merely written.
    if !yes("refused_before_arming") || count("refusals") == 0 {
        return Err(
            "every clock reading was granted, including those taken during \
             bring-up before the timer was armed. A reader that always answers \
             hands back 0 there -- not a clock standing at zero but NO CLOCK, \
             indistinguishable from the real thing, and that is what made a \
             packet held moments earlier look ancient"
                .to_string(),
        );
    }
    if count("grants") == 0 {
        return Err("no clock reading was ever granted".to_string());
    }

    let before = count("before");
    let after = count("after");
    let reads = count("reads");
    if !yes("advanced") || after <= before {
        return Err(format!(
            "the tick stood at {before} and read {after} after {reads} read(s): \
             no clock is running where the network stack can see it, and \
             nothing that needs to expire or be renewed can be built"
        ));
    }

    // A tick is as coarse as the divisor makes it, and anything timing against
    // it has to live with that.
    let a_second = count("ticks_a_second");
    if a_second == 0 {
        return Err(
            "the timer is programmed for no ticks a second, so a tick stands \
             for no span of time and nothing can be timed against it"
                .to_string(),
        );
    }

    println!(
        "A clock is running and the network stack can read it: the tick went \
         {before} to {after} across {reads} read(s), through the kernel's own \
         bridge for its interrupt-owned state, which granted {} reading(s) and \
         **refused {}** -- the refusals taken during bring-up, before the timer \
         was armed, where the honest answer is that there is no clock rather \
         than that it stands at zero. The timer is programmed for {a_second} \
         tick(s) a second, so a tick is about {} ms and nothing can be timed \
         finer. A first tick of {before} is this clock starting when interrupts \
         were armed, which is after every bit of network bring-up above.",
        count("grants"),
        count("refusals"),
        1000 / a_second.max(1)
    );
    Ok(())
}

/// The kernel's own event name for what the idle loop's attention has done.
const attention_event: &str = "kernel.network_device.attention";

/// What the idle loop's periodic attention amounted to.
///
/// A separate transcript from the plain smoke's, because it comes from a
/// separate image: every other smoke image stops at `qemu_exit_success` well
/// before `shell::run`, so **no smoke run has ever reached the kernel's idle
/// loop**. This one does.
/// The rules a run reported, at one moment.
const rule_event: &str = "bootstrap_shell.firewall.rule";

/// The opening policy, as somebody reading a run should find it.
///
/// Pinned here as well as in the source, because the source says what this
/// host was BUILT to open with and a run says what it DID. ADR 0353 argues for
/// exactly these two and no wider; a third rule appearing, or either of these
/// widening, should stop a run rather than pass unread.
const opening_rules: [(bool, &str, &str, &str, &str); 2] = [
    // Control messages, from this segment only.
    (true, "1", "null", "10.0.2.0", "24"),
    // The address server's port, from anywhere -- a lease may be offered
    // before this host knows what segment it is on.
    (true, "17", "68", "null", "null"),
];

/// What one rule record said.
fn the_rules_at(transcript: &str, when: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(rule_event) {
            continue;
        }
        if crate::record_string(&record, "when") != Some(when) {
            continue;
        }
        let at = crate::record_u64(&record, "at").unwrap_or_default() as usize;
        // Read back as written, `null` included: a reader that turned null
        // into 0 would read "any protocol" as "protocol 0", which is a real
        // protocol, and the rule would look narrower than it is.
        let say = |name: &str| match crate::record_u64(&record, name) {
            Some(number) => number.to_string(),
            None => crate::record_string(&record, name)
                .map(str::to_string)
                .unwrap_or_else(|| "null".to_string()),
        };
        found.push((
            at,
            format!(
                "{} {} {} {} {}",
                crate::record_bool(&record, "allows").unwrap_or(false),
                say("protocol"),
                say("to_port"),
                say("from"),
                say("from_prefix"),
            ),
        ));
    }
    found.sort_by_key(|(at, _)| *at);
    found
}

/// The rules, as data, at both moments a run reports them.
fn verify_the_rules(transcript: &str) -> Result<(), String> {
    let opening = the_rules_at(transcript, "opening");
    if opening.is_empty() {
        return Err(format!(
            "no `{rule_event}` with `when` of `opening`. A count says a policy \
             was set and not WHICH, and the opening policy is the one nobody \
             chose at a prompt"
        ));
    }
    if opening.len() != opening_rules.len() {
        return Err(format!(
            "the opening policy held {} rules; ADR 0353 argues for exactly {}",
            opening.len(),
            opening_rules.len()
        ));
    }
    for (at, (reported_at, said)) in opening.iter().enumerate() {
        if *reported_at != at {
            return Err(format!(
                "the opening rules were numbered {reported_at} where {at} was \
                 expected. First match wins, so the numbers are the policy"
            ));
        }
        let (allows, protocol, to_port, from, prefix) = opening_rules[at];
        let wanted = format!("{allows} {protocol} {to_port} {from} {prefix}");
        if said != &wanted {
            return Err(format!(
                "opening rule {at} reported `{said}`, and this host is built \
                 to open with `{wanted}`"
            ));
        }
    }

    // And the answer to somebody asking. Those two can differ -- the surface
    // adds a rule and takes it off again -- but the surface leaves the policy
    // as it found it, so by the end they agree.
    let asked = the_rules_at(transcript, "asked");
    if asked.is_empty() {
        return Err(format!(
            "no `{rule_event}` with `when` of `asked`, so `show` reported a \
             count and nothing a reader could show"
        ));
    }
    if asked != opening {
        return Err(
            "what `show` answered differs from what this host opened with, \
             and the surface is supposed to leave the policy as it found it"
                .to_string(),
        );
    }
    Ok(())
}

/// The firewall's surface: did the typed word reach the policy?
///
/// A separate record and a separate check, because the grammar's own tests and
/// the policy's own tests both pass while the WORD reaches neither.
fn verify_the_surface(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(surface_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{surface_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!(
            "the transcript carried no `{surface_event}`, so nothing typed at \
             the firewall. The grammar and the policy both have their own \
             tests, and both pass with the verb unwired"
        ));
    };
    let yes = |name: &str| crate::record_bool(&record, name).unwrap_or(false);

    // Each named on its own, because the control that unwires the verb leaves
    // THREE of these true: a check satisfied by nothing happening cannot tell
    // you anything happened.
    if !yes("added") {
        return Err(
            "a typed rule did not reach the policy. The verb is not wired, or \
             the policy would not take it"
                .to_string(),
        );
    }
    if !yes("as_typed") {
        return Err(
            "a rule reached the policy but not the rule that was typed. A \
             clause was dropped between the words and the rule -- which is a \
             policy nobody set, and counting the rules would not have caught it"
                .to_string(),
        );
    }
    if !yes("unread_changed_nothing") {
        return Err(
            "a line the grammar could not read still changed the policy. A \
             half-applied rule is worse than a refused one"
                .to_string(),
        );
    }
    if !yes("forgotten") {
        return Err("a rule could be added and not taken back off".to_string());
    }
    if !yes("default_opened") || !yes("default_closed_again") {
        return Err(
            "the default could not be set both ways from the surface, so a \
             run cannot show it is read rather than assumed"
                .to_string(),
        );
    }
    if !yes("as_found") {
        return Err(
            "the surface did not leave the policy as it found it. A probe that \
             widens the live policy and leaves it widened is a hole opened by \
             the thing meant to check there was not one"
                .to_string(),
        );
    }
    if !yes("every_one") {
        return Err("the surface reported a failure of its own".to_string());
    }
    Ok(())
}

/// What the firewall's surface reported, if it ran.
const surface_event: &str = "bootstrap_shell.firewall.surface";

pub fn verify_idle_transcript(transcript: &str) -> Result<(), String> {
    verify_the_surface(transcript)?;
    verify_the_rules(transcript)?;
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(attention_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{attention_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!(
            "the transcript carried no `{attention_event}`, so boot never \
             reached the shell's idle loop -- which is the one thing this \
             image exists to show"
        ));
    };
    let count = |name: &str| crate::record_u64(&record, name).unwrap_or_default();

    let passes = count("passes");
    let rounds = count("rounds");
    let declined = count("declined");
    let unreadable = count("unreadable");
    let interval = count("interval");

    if passes == 0 {
        return Err("the idle loop never went round".to_string());
    }
    if interval == 0 {
        return Err(
            "attention is set to run every 0 ticks, so it runs on every wake \
             and the interval decides nothing"
                .to_string(),
        );
    }
    if rounds == 0 {
        return Err(format!(
            "the loop went round {passes} time(s) and attention never ran once \
             ({unreadable} pass(es) found no clock). Nothing periodic happens \
             in the kernel's only steady state"
        ));
    }

    // The interval, checked rather than trusted. Attention must decline far
    // more often than it runs: a loop waking about a hundred times a second
    // against an interval of {interval} ticks cannot honestly run every time.
    if declined == 0 {
        return Err(format!(
            "attention ran on all {passes} pass(es) and declined none, against \
             an interval of {interval} tick(s). Either the interval is not \
             being applied or the clock is not advancing -- measured with the \
             interval check removed: this is exactly what that looks like"
        ));
    }
    if rounds > passes {
        return Err(format!(
            "attention ran {rounds} time(s) in {passes} pass(es)"
        ));
    }
    if rounds + declined + unreadable != passes {
        return Err(format!(
            "{passes} pass(es) but {rounds} ran, {declined} declined and \
             {unreadable} found no clock: a pass went unaccounted for"
        ));
    }

    // And whether a question nobody answered was asked again.
    //
    // Until this, an unanswered question was asked once and the packet behind
    // it waited out its welcome in silence. The two numbers have to agree with
    // each other: asking every `ask_again_after` ticks, `asks_at_most` times,
    // has to fill the span a packet waits, or the retry is decoration.
    let asked_again = count("asked_again");
    let asked_times = count("asked_times");
    let at_most = count("asks_at_most");
    let again_after = count("ask_again_after");
    if again_after == 0 || at_most == 0 {
        return Err(
            "a question is asked again after 0 ticks or at most 0 times, so \
             nothing is retried"
                .to_string(),
        );
    }
    if again_after < interval {
        return Err(format!(
            "a question is due again every {again_after} tick(s) but attention \
             only runs every {interval}, so the interval is the real retry rate \
             and the smaller number is a fiction"
        ));
    }
    if asked_again == 0 {
        return Err(format!(
            "no question was asked a second time in {rounds} round(s), though \
             one was outstanding for {} tick(s). An unanswered question is \
             asked once and the packet behind it waits out its welcome in \
             silence",
            rounds * interval
        ));
    }
    // Reading what arrives. `resolution_arrived` was registered only into the
    // table the boot probe builds on its own stack, so once this host settled
    // into the shell it read nothing and answered nothing -- which is to say
    // it was NOT REACHABLE. A station that cannot say "I hold this address"
    // cannot be sent anything, and the retry above asked into a silence
    // nothing was listening to.
    let frames_read = count("frames_read");
    let frames_acted_on = count("frames_acted_on");
    if frames_read == 0 {
        return Err(format!(
            "the idle loop took no frame off the wire in {rounds} round(s).              Nothing is listening once this host settles into the shell: a              question put to it goes unanswered, so it cannot be reached, and              every answer to its own questions is lost"
        ));
    }
    if frames_acted_on == 0 {
        return Err(format!(
            "{frames_read} frame(s) were read and no handler acted on any of              them. Reading a frame and doing nothing with it is not a receive              path"
        ));
    }
    if frames_acted_on > frames_read {
        return Err(format!(
            "{frames_acted_on} frame(s) were acted on out of {frames_read}              read. More handled than arrived means the two counters are not              counting the same thing"
        ));
    }
    // The payoff: a packet held for an address went out because the loop heard
    // the answer, rather than being given up on.
    if count("sent_after_waiting") == 0 {
        return Err(
            "no packet was ever sent after waiting for an address. Hearing an              answer is only worth doing if the packet held for it then goes              out"
                .to_string(),
        );
    }
    // More than one question outstanding. One slot did not survive the loop
    // reading answers: releasing a packet on an answer re-sends it, the
    // re-send asks, and that ask stole the slot from an unrelated question,
    // which then went un-retried.
    if count("questions_outstanding") < 2 {
        return Err(format!(
            "only {} question(s) outstanding. With one slot an answer about any              address cancels the retry of every other, and two things that both              need resolving cannot both be asked about",
            count("questions_outstanding")
        ));
    }
    // The gate, and what it let through. Every consumer used to decide for
    // itself and nothing counted what was turned away, so a packet this host
    // ignored and one it never received looked alike.
    let accepted = count("gate_accepted");
    let turned_away = count("gate_turned_away");
    if accepted == 0 {
        return Err(
            "the gate let nothing through. Every packet that arrived was turned \
             away, so nothing this host receives reaches a consumer"
                .to_string(),
        );
    }
    let by_reason =
        count("turned_away_elsewhere") + count("turned_away_protocol") + count("turned_away_port");
    if by_reason > turned_away {
        return Err(format!(
            "{by_reason} refusal(s) are accounted for by reason but only \
             {turned_away} were counted in all. The per-reason tallies and the \
             total disagree, so neither can be read"
        ));
    }
    // A datagram delivered, and a lease re-recorded from one. Until the gate
    // existed a UDP arrival was read, counted and dropped, so the
    // acknowledgement to a renewal sent from the loop was never read.
    if count("datagrams") == 0 {
        return Err(
            "no datagram was delivered. A UDP arrival is read, counted and \
             dropped, which is what left a renewal unheard"
                .to_string(),
        );
    }
    if count("leases_reread") == 0 {
        return Err("no lease was re-recorded from an arriving reply. The \
             acknowledgement to a renewal is not read, so the lease this host \
             times its address by is only ever the one it took at boot"
            .to_string());
    }
    // The battery of made-up arrivals. 0351 measured a gate that always said
    // yes and got a run IDENTICAL field for field, because nothing refusable
    // ever arrives on this segment. These are the cases that make it answer.
    let cases = count("gate_cases");
    let as_expected = count("gate_as_expected");
    if cases == 0 {
        return Err(
            "no case was put in front of the gate. Every refusal it can reach \
             is then exercised by unit tests and by nothing a run can see"
                .to_string(),
        );
    }
    if as_expected != cases {
        let named = [
            (
                "case_echo_for_us",
                "a control message for this host was not allowed",
            ),
            (
                "case_datagram_on_our_port",
                "a datagram on the port this host answers was not allowed",
            ),
            (
                "case_addressed_elsewhere",
                "a packet addressed to another host was not refused",
            ),
            (
                "case_protocol_unhandled",
                "a protocol nothing here handles was not refused",
            ),
            (
                "case_port_unhandled",
                "a port nothing here answers was not refused",
            ),
            (
                "case_not_a_packet",
                "something that is not a packet was not refused",
            ),
            (
                "case_refused_by_a_rule",
                "a rule that refuses something did not refuse it",
            ),
        ];
        for (field, what) in named {
            if !crate::record_bool(&record, field).unwrap_or(false) {
                return Err(format!(
                    "{what} ({as_expected} of {cases} cases went as expected). \
                     The gate is not deciding what it is written to decide"
                ));
            }
        }
        return Err(format!(
            "{as_expected} of {cases} cases went as expected and every case \
             reads as true. The tally and the cases disagree"
        ));
    }
    // Every frame offered reached the gate. Without this a battery that built
    // no frame at all would pass every case by never testing one.
    let moved = count("gate_accepted_moved") + count("gate_refused_moved");
    if moved != cases {
        return Err(format!(
            "{cases} case(s) were offered but the gate's counters moved by \
             {moved}. Frames that never reached the gate cannot have been \
             judged by it, and a battery that built none would pass every case \
             by never testing one"
        ));
    }
    // The policy. An empty one refuses everything, which is the right default
    // and the wrong behaviour: with no rules this host answers nothing and
    // cannot renew its own lease.
    if count("policy_rules") == 0 {
        return Err(
            "no rule is in force. An empty policy refuses everything, so this \
             host answers nothing and cannot keep its own address"
                .to_string(),
        );
    }
    if !crate::record_bool(&record, "policy_default_refuses").unwrap_or(false) {
        return Err(
            "the policy's default is to allow. A packet is then accepted \
             because no rule objected rather than because a rule wanted it, \
             which is the opposite of what a filter is for"
                .to_string(),
        );
    }
    if count("allowed_by_rule") == 0 {
        return Err(
            "no packet was allowed by a rule. Either nothing arrived or the \
             rules decide nothing, and the accepted count cannot tell which"
                .to_string(),
        );
    }
    if count("refused_by_rule") == 0 {
        return Err(
            "no rule ever refused anything. A policy whose rules only ever \
             allow is indistinguishable from no rules at all behind a \
             refusing default"
                .to_string(),
        );
    }
    if asked_times > at_most {
        return Err(format!(
            "the outstanding question was asked {asked_times} time(s) against a \
             cap of {at_most}: this host will keep asking about an address \
             nobody holds"
        ));
    }

    // And whether the periodic sweep actually swept. A loop that runs on time
    // and does nothing is not a demonstration -- measured: with the probe
    // stopped at three rounds it ran on time and gave up on nothing, because
    // the third round sits exactly on the boundary and the boundary is `>`.
    if !crate::record_bool(&record, "held_for_the_loop").unwrap_or(false) {
        return Err(
            "nothing was held for the idle loop to find, so a sweep that gave \
             up on nothing cannot be told from one that does not work"
                .to_string(),
        );
    }
    let given_up_on = count("given_up_on");
    if given_up_on == 0 {
        return Err(format!(
            "attention ran {rounds} time(s) over {} tick(s) of interval and gave \
             up on nothing, though a packet was held for it with a measurable \
             age. The loop runs on time and does no work",
            rounds * interval
        ));
    }

    // The packet held before the timer was armed must still be there. The
    // periodic path is a second way into `expire`, and it must honour the same
    // rule: nothing is dropped for an age nobody read.
    if count("waiting_now") == 0 {
        return Err(
            "nothing is waiting any more, but the packet held before the timer \
             was armed has an age nobody can measure and must survive every \
             sweep. The periodic path is a second way into `expire` and it has \
             to honour the same rule"
                .to_string(),
        );
    }

    println!(
        "The kernel's idle loop is doing periodic work: {passes} pass(es) \
         through `shell::run_session`, of which attention ran {rounds} time(s) \
         and declined {declined} against an interval of {interval} tick(s) \
         (about {} ms), finding no clock on {unreadable}. It gave up on {} \
         packet(s) that had waited past answering, with {} still waiting, and \
         asked an unanswered question {} more time(s) -- {} in all against a cap \
         of {}, every {} tick(s), which together fill the span a packet waits so \
         that nothing is given up on before its question has had every chance. \
         This \
         is the first smoke image to get past `qemu_exit_success` into the loop \
         the shipped kernel actually sits in.",
        interval * 10,
        count("given_up_on"),
        count("waiting_now"),
        asked_again,
        asked_times,
        at_most,
        again_after
    );
    Ok(())
}

/// The kernel's own event name for giving up on packets that waited too long.
const expiry_event: &str = "kernel.network_device.expiry";

/// Whether packets that waited past answering are ever taken back.
///
/// The first use of the clock. A packet held for an address that never answers
/// used to hold its slot for the whole of boot; this is whether a clock reading
/// actually frees it, and -- the part that matters -- whether it is a clock
/// reading doing the work rather than the sweep simply dropping whatever it
/// finds.
fn verify_expiry(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(expiry_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{expiry_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!("the transcript carried no `{expiry_event}`"));
    };
    let count = |name: &str| crate::record_u64(&record, name).unwrap_or_default();

    let waiting_before = count("waiting_before");
    if waiting_before == 0 {
        return Err(
            "nothing was waiting for an address, so there was nothing to give \
             up on and this measures nothing. The run above is supposed to \
             leave a packet held for a stranger"
                .to_string(),
        );
    }

    // The control, carried in the record itself. A sweep taken before anything
    // has waited long enough must free nothing: one that empties the table
    // whatever the clock says is not an expiry, it is a drop.
    let budget = count("waits_for");
    let early = count("swept_early");
    if early != 0 {
        return Err(format!(
            "a sweep taken after {} tick(s) gave up on {early} packet(s) against \
             a budget of {budget}. Measured with the clock taken out of the \
             comparison: this is exactly what that looks like, and it is a drop \
             wearing an expiry's name",
            count("longest_wait_before")
        ));
    }

    let waited = count("waited_ticks");
    if waited <= budget {
        return Err(format!(
            "only {waited} tick(s) passed against a budget of {budget}, so \
             nothing had waited long enough yet and the sweep below proves \
             nothing either way"
        ));
    }

    // Nothing held at an unmeasurable time may be given up on. This is the
    // guard the whole record exists for: the delivery run holds packets before
    // the timer is armed, and recording a zero for their time made them look
    // ancient the moment a clock started.
    let unknown = count("unknown_time_before");
    let measurable = waiting_before.saturating_sub(unknown);
    if !crate::record_bool(&record, "held_with_a_time").unwrap_or(false) {
        return Err(format!(
            "nothing was held with a knowable age -- {waiting_before} waiting, \
             {unknown} of them at a time nobody can measure -- so a sweep that \
             frees something would be freeing it against an age nobody read"
        ));
    }

    // And the cross-check that actually catches a lying reader.
    //
    // The guard below compares the sweep against the measurable count -- but if
    // the clock reader fabricates a time instead of refusing, **both numbers
    // move together** and the comparison passes. Measured: with the refusal
    // substituted for a zero, `unknown_time_before` reads 0 and the sweep takes
    // both packets without tripping it.
    //
    // What does not move is the fact that the delivery run holds packets at
    // `lib.rs:357`, before the timer is armed at 681. At least one waiting
    // packet must therefore have no knowable age. If none does, either that
    // ordering changed -- which is worth stopping for -- or something handed
    // out a time it never read.
    if unknown == 0 {
        return Err(
            "every waiting packet had a knowable age, but the delivery run \
             holds packets before the timer is armed, so at least one cannot \
             have. Measured with a reader that substitutes zero for a refusal: \
             this is exactly what that looks like, and the sweep then takes \
             both packets without tripping any count"
                .to_string(),
        );
    }

    let swept = count("swept");
    if swept > measurable {
        return Err(format!(
            "{swept} packet(s) were given up on but only {measurable} had a \
             measurable age ({waiting_before} waiting, {unknown} held before the \
             timer was armed). Something was dropped against an age nobody read, \
             which is exactly the bug: a packet held moments earlier looks \
             ancient the instant a clock starts"
        ));
    }
    if swept == 0 {
        return Err(format!(
            "{waiting_before} packet(s) waited {waited} tick(s), past a budget \
             of {budget}, and none was given up on. Measured by freezing the \
             clock the sweep reads: a packet held for an address that never \
             answers then keeps its slot for the whole of boot"
        ));
    }
    if swept > waiting_before {
        return Err(format!(
            "{swept} packet(s) were given up on but only {waiting_before} were \
             waiting"
        ));
    }

    let left = count("waiting_after");
    if left + swept != waiting_before {
        return Err(format!(
            "{waiting_before} were waiting, {swept} given up on and {left} left: \
             a slot went missing or appeared from nowhere"
        ));
    }

    println!(
        "Packets that waited past answering are taken back: {waiting_before} was \
         waiting, a sweep at {} tick(s) old gave up on none of them against a \
         budget of {budget} ({} ms), and after {waited} tick(s) had passed a \
         second sweep gave up on {swept}, leaving {left}. The first sweep is the \
         control and it is in the record: without a clock in the comparison it \
         frees the packet immediately, and with the clock frozen the second one \
         frees nothing though the world moved on.",
        count("longest_wait_before"),
        budget * 10
    );
    Ok(())
}

/// The kernel's own event name for arming the device's interrupt.
const armed_event: &str = "kernel.network_device.armed";

/// Whether an interrupt was actually delivered and serviced.
///
/// This is the first thing in this driver that the hardware caused rather than
/// the kernel asked for. Everything before it was polled.
fn verify_armed(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(armed_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{armed_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!("the transcript carried no `{armed_event}`"));
    };
    let count = |name: &str| crate::record_u64(&record, name).unwrap_or_default();
    let yes = |name: &str| crate::record_bool(&record, name).unwrap_or(false);

    if !yes("published") {
        return Err(
            "the handler was never given what it needs to service the device, \
             so no line should have been unmasked and none was"
                .to_string(),
        );
    }
    if !yes("unmasked") {
        return Err(format!(
            "line {} was not unmasked. The controllers are read back rather \
             than trusted, so this is the write not having taken effect -- on \
             a line past the first controller, most likely the cascade left \
             closed, which arms a source whose path to the processor is shut",
            count("line")
        ));
    }

    // Everything below is only measured once the line was opened. On an early
    // return these fields keep the value they were initialised with, and a
    // guard that did not check `unmasked` first would pass on them vacuously.
    let serviced = count("serviced");
    if serviced == 0 {
        return Err(
            "the line was unmasked, the device's pin was already asserted, \
             and no handler ran. Nothing was delivered"
                .to_string(),
        );
    }
    let unreadable = count("unreadable");
    if unreadable != 0 {
        return Err(format!(
            "{unreadable} of {serviced} services could not read the device's \
             status byte. Reading it is what lowers the pin, so a service that \
             cannot read it has not acknowledged anything"
        ));
    }

    // Bit zero is a queue the device advanced: evidence the handler saw a real
    // signal rather than merely ran.
    const queue_signalled: u64 = 1;
    let last = count("last_signal");
    if last & queue_signalled == 0 {
        return Err(format!(
            "a handler ran {serviced} time(s) and the last signal it read was \
             {last}. Bit zero is a queue the device advanced, so this handler \
             ran without the device having asked for it"
        ));
    }

    // Measured: with the status read removed the kernel never gets past the
    // interrupt and the run dies on its deadline. With it in place the pin is
    // down by the time this is read.
    if yes("pin_asserted") {
        return Err(
            "a handler ran and the device's pin is still asserted. On a \
             level-triggered line that re-enters forever, and the only reason \
             this transcript exists is that it has not yet"
                .to_string(),
        );
    }
    if !yes("still_unmasked") {
        return Err(
            "the line was unmasked and is masked again. The mask policy owns \
             these registers, so something wrote a whole mask byte and revoked \
             this line along with it"
                .to_string(),
        );
    }

    println!(
        "An interrupt was delivered and serviced: line {}, {serviced} \
         service(s), none unreadable, last signal {last} -- bit zero, a queue \
         the device advanced. The pin is down, lowered by the handler reading \
         the status byte, and the line is still unmasked. This is the first \
         thing in this driver the hardware caused rather than the kernel \
         asked for.",
        count("line")
    );
    Ok(())
}

/// The kernel's own event name for how the device could interrupt.
const interrupt_event: &str = "kernel.network_device.interrupts";

/// How the device could be made to interrupt, if anything listened.
///
/// Delivery needs a mechanism, and **which mechanism is not a choice this
/// kernel gets to make**: it is a property of the function, different for each
/// of the three ways PCI delivers an interrupt. Building the wrong one is work
/// spent on a mechanism the device does not have.
fn verify_interrupts(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(interrupt_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{interrupt_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!("the transcript carried no `{interrupt_event}`"));
    };
    let count = |name: &str| crate::record_u64(&record, name).unwrap_or_default();
    let yes = |name: &str| crate::record_bool(&record, name).unwrap_or(false);

    if !yes("found") {
        return Err(
            "the device was not on the bus when it was asked how it could \
             interrupt, though the rest of this transcript drove it"
                .to_string(),
        );
    }
    if !yes("possible") {
        return Err(
            "the device has no pin and no message-signalled capability, so \
             nothing can deliver an interrupt from it however its own status \
             byte reads. A vector allocated for it would go unused"
                .to_string(),
        );
    }

    // A pin with no line is a pin nothing is listening to, and the two are
    // read from different halves of one word -- so a reader that took them
    // the wrong way round would report a function on INTA# wired to line 11
    // as a function on pin 11, which is not a pin at all.
    let pin = count("pin");
    let line = count("line");
    if yes("wired") && (pin == 0 || pin > 4 || line == 0xff) {
        return Err(format!(
            "wired delivery was claimed with pin {pin} and line {line}. A pin \
             is 1 to 4 and a line of 255 is one firmware did not assign"
        ));
    }
    if yes("pin_disabled") && yes("wired") {
        return Err(
            "the function is wired and forbidden from using its pin, so the \
             line it is wired to will never be asserted"
                .to_string(),
        );
    }

    let how = if yes("wired") && yes("message_signalled_extended") {
        "both a wired pin and message signalling"
    } else if yes("wired") {
        "a wired pin and no message signalling"
    } else {
        "message signalling and no usable pin"
    };
    println!(
        "The device offers {how}: pin {pin}, line {line}, \
         message-signalled {}, extended {}. This decides which mechanism a \
         handler would be built on; nothing here builds one.",
        yes("message_signalled"),
        yes("message_signalled_extended"),
    );
    Ok(())
}

/// The kernel's own event name for what the device signals.
const signal_event: &str = "kernel.network_device.signals";

/// What the device has been signalling while nobody listened.
///
/// No interrupt is taken and none is configured. The narrower question, which
/// has to be settled first: **is the device telling anybody?** A driver that
/// polls cannot tell a device that signals from one that does not, and the
/// case for wiring an interrupt rests on there being something to deliver.
fn verify_signals(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(signal_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{signal_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!("the transcript carried no `{signal_event}`"));
    };
    let count = |name: &str| crate::record_u64(&record, name).unwrap_or_default();
    let yes = |name: &str| crate::record_bool(&record, name).unwrap_or(false);

    if !yes("described") {
        return Err(
            "the device describes no interrupt-status byte. The capability \
             that names one has been decoded since this driver was written and \
             was never mapped, so its absence here would mean the decoding was \
             of something that is not there"
                .to_string(),
        );
    }
    if !yes("before_read") || !yes("after_read") {
        return Err(
            "the interrupt-status byte is described and could not be read. A \
             window was admitted over it at bring-up, so a read that fails is \
             the region and not the device"
                .to_string(),
        );
    }

    // The finding. Bit zero is a queue the device advanced.
    const queue_signalled: u64 = 1;
    let before = count("before");
    let after = count("after");
    if after & queue_signalled == 0 {
        return Err(format!(
            "a frame was sent and read and the device signalled {after}. Bit \
             zero is a queue it advanced, and it advanced one -- so either it \
             does not signal, or something else read the byte first and \
             cleared it"
        ));
    }
    if before & queue_signalled == 0 {
        return Err(format!(
            "the device signalled {before} before anything was asked of it, \
             where bit zero was expected. Bring-up advances both queues, so \
             this is where the evidence is that the device has been signalling \
             all along and nothing has ever read it"
        ));
    }

    // Read-to-clear, which is what makes every reading of this register a
    // statement about the past rather than the present.
    let again = count("again");
    if again != 0 {
        return Err(format!(
            "reading the interrupt-status byte twice in a row reported \
             {again} the second time. It clears on read, so a second read \
             that still shows a signal means it does not -- and every reading \
             of it would be a lie about when the signal happened"
        ));
    }

    // The acknowledgement question, which a handler cannot be written without.
    // Measured: with every status read suppressed the pin stays asserted, and
    // with them in place it goes down. So reading the byte is what lowers the
    // line -- and on a level-triggered input a handler that does not read it
    // will re-interrupt forever.
    if yes("pin_checked_afterwards") && yes("pin_asserted_afterwards") {
        return Err(
            "the status byte was read down to zero and the interrupt pin is \
             still asserted. Then reading the byte is not what acknowledges \
             the interrupt, and a handler built on the assumption that it is \
             would leave the line up and re-enter forever"
                .to_string(),
        );
    }

    let frames = count("frames");
    if frames == 0 {
        return Err(
            "nothing was received, so the signal this reports cannot be \
             attributed to a queue advancing"
                .to_string(),
        );
    }

    println!(
        "The device describes an interrupt-status byte, and it has been using \
         it: {before} was already set before anything was asked of it, and \
         {after} after {frames} frame(s) moved -- bit zero, a queue it \
         advanced. Read twice in a row the second read reports {again}, so it \
         clears on read. Nothing in this kernel has ever listened to it, and \
         nothing here listens yet: what is established is that there is \
         something to deliver."
    );
    Ok(())
}

/// The kernel's own event name for dispatching what arrives.
const delivery_event: &str = "kernel.network_device.delivery";

/// Whatever arrives going to whoever registered for it.
fn verify_delivery(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(delivery_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{delivery_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!("the transcript carried no `{delivery_event}`"));
    };
    let count = |name: &str| crate::record_u64(&record, name).unwrap_or_default();

    let registered = count("registered");
    if registered != 2 {
        return Err(format!(
            "{registered} protocol(s) are handled, where two were registered"
        ));
    }
    // Two handlers for one protocol is a question about which runs, and
    // answering it silently either way is worse than refusing.
    let duplicate = crate::record_string(&record, "duplicate_refusal").unwrap_or_default();
    if duplicate != "already_handled" {
        return Err(format!(
            "registering a second handler for a protocol that already has one \
             gave {duplicate:?}, where `already_handled` was expected. An \
             empty refusal means two handlers are registered for one protocol \
             and which of them runs is whatever the table's order happens to be"
        ));
    }

    let read = count("read");
    if read == 0 {
        return Err("nothing was read, so nothing was dispatched".to_string());
    }
    let delivered = count("delivered");
    let unclaimed = count("unclaimed");
    let not_for_us = count("not_for_us");
    let unreadable = count("unreadable");
    let accounted = delivered + unclaimed + not_for_us + unreadable;
    if accounted != read {
        return Err(format!(
            "{read} frame(s) were read and {accounted} accounted for \
             ({delivered} delivered, {unclaimed} unclaimed, {not_for_us} for \
             another host, {unreadable} unreadable). A frame that is read and \
             not counted anywhere is one that was dropped quietly"
        ));
    }

    // What the dispatcher decided against what the handler saw. The first is
    // a count of decisions; only the second is evidence that a decision
    // became a call.
    let resolution_seen = count("resolution_seen");
    if resolution_seen != delivered {
        return Err(format!(
            "the dispatcher counted {delivered} delivery(ies) and the handler \
             counted {resolution_seen} call(s). The first is what was \
             decided and the second is what happened, so they disagreeing \
             means a frame was recorded as delivered and never handed over"
        ));
    }
    if delivered == 0 {
        return Err(
            "frames were read and none reached a handler. Something was asked \
             of the segment, and the answer carries a protocol that is \
             registered"
                .to_string(),
        );
    }

    // Answering. Until this, the kernel could ask who holds an address and
    // learn the answer, but nothing on the segment could ever find it -- and a
    // host that never answers is one nothing can send a first frame to.
    //
    // Measured: the segment never asks. Every resolution message that arrives
    // is a reply to a question of ours, so a question is built and handed to
    // the *same* dispatcher, which is the only way to exercise the wiring
    // rather than just the function.
    if !crate::record_bool(&record, "question_put_to_us").unwrap_or(false) {
        return Err(
            "the dispatcher did not accept a question put to this kernel. \
             Nothing on this segment ever asks, so without that question the \
             answering path has nothing to answer and would go unexercised"
                .to_string(),
        );
    }
    let tally = |name: &str| crate::record_u64(&record, name).unwrap_or_default();
    let questions = tally("resolution_questions");
    let answers = tally("resolution_answers");
    let refused = tally("resolution_answers_refused");
    let declined = tally("resolution_answers_declined");
    if questions == 0 {
        return Err(
            "a question was put to this kernel and none was counted as a \
             question, so whatever the dispatcher accepted was not read as one"
                .to_string(),
        );
    }
    if answers == 0 {
        return Err(format!(
            "{questions} question(s) about this kernel's own address, and no \
             answer went out: {refused} the device refused and {declined} this \
             kernel declined to make. Nothing on the segment can discover this \
             machine"
        ));
    }
    if refused != 0 {
        return Err(format!(
            "{refused} answer(s) were built and the device would not send \
             them. The claim was made and never left the machine"
        ));
    }
    if declined != 0 {
        return Err(format!(
            "{declined} question(s) were declined. Each is this kernel \
             refusing to claim an address -- correct when the question is \
             about somebody else's, a fault when it is about its own"
        ));
    }

    // Being pinged. The same asymmetry one layer up: this kernel could ask to
    // be echoed and read the answer to its own question, and nothing could
    // answer somebody else's. Being pinged is the first thing anybody does to a
    // machine on a network, and the first end-to-end proof that every layer
    // under it works.
    //
    // Nothing on this segment pings us either, so a ping is built and handed to
    // the same dispatcher, exactly as the question above is.
    if !crate::record_bool(&record, "ping_put_to_us").unwrap_or(false) {
        return Err(
            "the dispatcher did not accept a ping put to this kernel, so the \
             answering path had nothing to answer"
                .to_string(),
        );
    }
    let pings = tally("echo_questions");
    let echoes = tally("echo_answers");
    let echoes_refused = tally("echo_answers_refused");
    let echoes_declined = tally("echo_answers_declined");
    if pings == 0 {
        return Err(
            "a ping was put to this kernel and nothing counted it, so whatever \
             the dispatcher accepted was not read as one"
                .to_string(),
        );
    }
    if echoes == 0 {
        return Err(format!(
            "{pings} ping(s) addressed to this kernel and no answer went out: \
             {echoes_refused} the send refused and {echoes_declined} this \
             kernel declined to make. The machine does not answer a ping"
        ));
    }
    if echoes_refused != 0 {
        return Err(format!(
            "{echoes_refused} answer(s) were built and could not be sent. \
             Measured: that is what a ping from a host this kernel has never \
             heard of produces, because there is nowhere to send the answer -- \
             it does not queue a packet behind a question it has yet to ask"
        ));
    }
    if echoes_declined != 0 {
        return Err(format!(
            "{echoes_declined} ping(s) were declined. Measured: a body whose \
             own sum is wrong under a perfectly good header, and a packet \
             addressed to another host, both land here -- correct in both \
             cases, and a fault for a sound ping addressed to us"
        ));
    }

    // Speaking to a stranger. A packet addressed to a host whose hardware
    // address is unknown used to be built and then dropped, so this kernel
    // could only ever talk to a host it had already heard from and every
    // *first* word to a stranger was lost.
    if !crate::record_bool(&record, "held_for_a_stranger").unwrap_or(false) {
        return Err(
            "a packet to a host this kernel has never heard of was not held \
             back. Measured with the hold removed: nothing waits, the answer \
             arrives, and there is nothing left to send -- which is the \
             behaviour this is meant to replace"
                .to_string(),
        );
    }
    if !crate::record_bool(&record, "answer_put_to_us").unwrap_or(false) {
        return Err(
            "no answer naming that host was accepted by the dispatcher. \
             Nothing on this segment answers for an address nobody holds, so \
             without it the release path never runs and would read as working"
                .to_string(),
        );
    }
    let waited = tally("waited_for_an_address");
    let went = tally("sent_after_waiting");
    let stuck = tally("unsent_after_waiting");
    if waited == 0 {
        return Err(
            "an address was learned and no packet was waiting for it. The hold \
             and the release are separate halves, and this is the half that \
             takes the packet back out"
                .to_string(),
        );
    }
    if went == 0 {
        return Err(format!(
            "{waited} packet(s) came out of the table and none went out, \
             {stuck} refused. A packet is taken once, so one taken and not \
             sent is one lost -- the honest outcome, and still a loss"
        ));
    }
    if stuck != 0 {
        return Err(format!(
            "{stuck} packet(s) were taken out and could not be sent. The \
             address had just been learned, so the send had everything it needed"
        ));
    }

    // The design claim. A handler called from inside the device borrow still
    // runs and still counts -- only its attempt to use the device fails, and
    // it fails silently. Nothing but this field distinguishes the two shapes.
    if !crate::record_bool(&record, "handler_reached_device").unwrap_or(false) {
        return Err(
            "a handler could not borrow the device while it ran. That is what \
             happens when dispatch is done from inside the borrow instead of \
             after it: the handler is still called and still counted, so \
             every other number here looks right, and a handler that wanted \
             to answer the frame it was given would be refused by its own \
             dispatcher"
                .to_string(),
        );
    }

    println!(
        "Two protocols were registered, a third registration for one of them \
         refused as already_handled, and {read} frame(s) read without knowing \
         what would arrive: {delivered} delivered, {unclaimed} unclaimed, \
         {not_for_us} for another host, {unreadable} unreadable -- every one \
         accounted for. The handler itself counted {resolution_seen}, and \
         borrowed the device from inside its own call, which only works \
         because dispatch happens after the borrow is released."
    );
    Ok(())
}

/// The kernel's own event name for asking the segment for an address.
const address_event: &str = "kernel.network_device.address";

/// An address this kernel was granted rather than one it assumed.
fn verify_address(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(address_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{address_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!("the transcript carried no `{address_event}`"));
    };
    let text = |name: &str| crate::record_string(&record, name).unwrap_or_default();
    let yes = |name: &str| crate::record_bool(&record, name).unwrap_or(false);

    // Nothing held before asking. The point of the exchange is that the
    // address is granted and not assumed, and a kernel that already held one
    // would be proving nothing by then being given it.
    if yes("held_before") {
        return Err(
            "this kernel already held an address before it asked for one, so \
             the exchange that follows establishes nothing about where the \
             address came from"
                .to_string(),
        );
    }
    if !yes("discovered") {
        return Err(format!(
            "no discover went out: {}. It is a broadcast from no address at \
             all, which is the one send that cannot go through a lookup",
            text("discover_refusal")
        ));
    }
    let offered = text("offered");
    if offered.is_empty() || offered == "0.0.0.0" {
        return Err(format!("nothing was offered: {}", text("offer_refusal")));
    }
    if !yes("claimed") {
        return Err(format!("no request went out: {}", text("claim_refusal")));
    }

    // The grant. An offer is not a grant: a host that starts using an offered
    // address has taken one that was never given it, so this is the field
    // that says an address is actually held.
    let granted = text("granted");
    if granted.is_empty() || granted == "0.0.0.0" {
        return Err(format!(
            "{offered} was offered and nothing was acknowledged: {}. An offer \
             is not a grant",
            text("claim_refusal")
        ));
    }
    if granted != offered {
        return Err(format!(
            "{offered} was offered and {granted} acknowledged. A server that \
             grants an address other than the one it offered has granted this \
             host somebody else's"
        ));
    }
    let by = text("granted_by");
    if by.is_empty() || by == "0.0.0.0" {
        return Err(
            "an address was granted and nothing says by whom. A renewal has \
             to go back to the server that granted it, so a grant with no \
             grantor is one that can never be renewed"
                .to_string(),
        );
    }
    if !yes("held_after") {
        return Err(format!(
            "{granted} was acknowledged and this kernel does not hold it. \
             Everything that sends from an address now sends from nothing"
        ));
    }

    println!(
        "The kernel held no address, broadcast a discover from none at all, \
         was offered {offered}, requested that same address by name, and had \
         it acknowledged by {by} -- in {} read(s) of the queue. It holds \
         {granted} because the segment granted it, not because the source \
         says so.",
        crate::record_u64(&record, "polls").unwrap_or_default()
    );
    Ok(())
}

/// The kernel's own event name for sending by protocol address.
const addressed_event: &str = "kernel.network_device.addressed";

/// Sending to a host named only by its protocol address.
///
/// What this can and cannot establish is worth stating plainly, because one
/// of its two findings is about the segment and not the kernel.
///
/// **Established:** sending to a host whose hardware address was never learned
/// refuses with `address_unknown`, by lookup, before any device is borrowed;
/// and sending to the host that answered earlier succeeds with nothing in the
/// call naming a hardware address.
///
/// **Not established here:** that the learned address is what reached the
/// host. The same frame sent to a hardware address no host holds is *also*
/// answered by this backend -- measured, three runs of three, with the real
/// send removed entirely so that a leftover reply could not explain it. The
/// destination field is therefore not what gets a frame delivered on this
/// segment, and no live run against it can tell a correctly addressed frame
/// from a misaddressed one. That the destination holds the learned address is
/// established by the seven host tests that read the bytes.
fn verify_addressed(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(addressed_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{addressed_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!("the transcript carried no `{addressed_event}`"));
    };

    // The refusal, which is this brick's actual claim: a caller that asks to
    // send to a host nobody has heard of is told so, rather than having a
    // frame go out to whatever six bytes happened to be lying around.
    let unknown = crate::record_string(&record, "unknown_refusal").unwrap_or_default();
    if unknown != "address_unknown" {
        return Err(format!(
            "sending to a host that was never learned gave {unknown:?}, where \
             `address_unknown` was expected. An empty refusal means a frame \
             went out to an address this kernel does not have"
        ));
    }

    // The refusal says "ask again later". This is what says there will be
    // something to ask about: the refused send recorded the question on its
    // way out, so an answer to it can be believed when it arrives.
    let outstanding = crate::record_string(&record, "asked_after_refusal").unwrap_or_default();
    if outstanding != "10.0.2.77" {
        return Err(format!(
            "after refusing to send to 10.0.2.77 the table has {outstanding:?} \
             outstanding. The refusal tells a caller to try again once the \
             address is known, and nothing will ever learn it if the question \
             was not recorded -- so the advice would be a dead end"
        ));
    }

    if !crate::record_bool(&record, "sent").unwrap_or(false) {
        let refusal = crate::record_string(&record, "sent_refusal").unwrap_or_default();
        return Err(format!(
            "sending to the host that answered earlier, by its protocol \
             address, refused with {refusal:?}. Its hardware address is in \
             the table -- the recall says so -- so the lookup is what failed"
        ));
    }
    let bytes = crate::record_u64(&record, "sent_bytes").unwrap_or_default();
    // Fourteen of header and twenty-eight of body. Pinned exactly, because a
    // frame reported as longer than it is has the device transmitting whatever
    // followed the body.
    const expected_bytes: u64 = 14 + 28;
    if bytes != expected_bytes {
        return Err(format!(
            "{bytes} bytes were reported sent, where {expected_bytes} is a \
             header and the body that was handed over. A frame longer than \
             its contents is one with somebody else's bytes on the end"
        ));
    }
    if !crate::record_bool(&record, "answered").unwrap_or(false) {
        return Err(
            "the frame addressed by lookup went out and nothing came back. \
             The segment answers this question when it is broadcast, so a \
             silence here is the frame"
                .to_string(),
        );
    }

    // A tripwire, not an assertion about the kernel. This backend answers a
    // frame addressed to a host that does not exist, so the control cannot
    // discriminate; if it ever stops doing so, the control becomes meaningful
    // and this check should start requiring it to be false.
    let fiction = crate::record_bool(&record, "answered_fiction").unwrap_or(false);
    if !fiction {
        return Err(
            "a frame addressed to a hardware address no host holds was NOT \
             answered. That is the better outcome, and it means this \
             backend has begun honouring the destination field -- so the \
             control can now tell a correctly addressed frame from a \
             misaddressed one, and this check should require it. Change the \
             check; do not change the kernel"
                .to_string(),
        );
    }

    println!(
        "A host that was never learned refused with address_unknown, by \
         lookup, before any device was borrowed, leaving {outstanding} \
         outstanding so a later attempt has something to go on. The host that answered \
         earlier was then sent {bytes} bytes addressed by lookup alone -- no \
         hardware address named anywhere in the call -- and answered. The \
         same frame to a host that does not exist is answered too, so this \
         segment does not honour the destination field: that the learned \
         address is in the frame is established by host tests reading the \
         bytes, not by this run."
    );
    Ok(())
}

/// The kernel's own event name for what it still knows.
const recall_event: &str = "kernel.network_device.recall";

/// What survived the call that learned it.
///
/// The point of the whole brick, and the reason this is a separate event and
/// not another field on the speech: it is emitted after the speech has
/// returned, borrows no device and reads no frame. An address appearing here
/// is one the kernel kept, because there is nowhere else it could come from.
fn verify_recall(transcript: &str, learned: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(recall_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{recall_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!(
            "the kernel learned an address and never reported \
             `{recall_event}`, so nothing established that it kept it"
        ));
    };
    if !crate::record_bool(&record, "borrowed").unwrap_or(false) {
        let refusal = crate::record_string(&record, "refusal").unwrap_or_default();
        return Err(format!(
            "the neighbour table could not be borrowed after the speech: \
             {refusal}. Nothing holds it by then, so this is the borrow \
             protocol and not contention"
        ));
    }
    if !crate::record_bool(&record, "found").unwrap_or(false) {
        return Err(
            "the kernel was asked for the address it learned and did not have \
             it. The answer arrived and was read -- the speech says so -- so \
             this is the keeping of it and nothing earlier"
                .to_string(),
        );
    }
    let recalled = crate::record_string(&record, "recalled").unwrap_or_default();
    if recalled != learned {
        return Err(format!(
            "the kernel learned {learned} from the segment and recalled \
             {recalled}. One of the two is not the address of the host that \
             answered"
        ));
    }
    let known = crate::record_u64(&record, "known")
        .ok_or_else(|| format!("`{recall_event}` carried no `known`"))?;
    // Two, and exactly two: the gateway, which answered on the wire, and the
    // stranger that an answer was put to this kernel about, to exercise the
    // release of a held packet. Delivery runs before this, so both are known
    // by now.
    //
    // Kept exact rather than loosened. `learn` refuses an answer about an
    // address nothing asked after, so the table can only hold hosts this
    // kernel asked about -- and a count above two would mean that refusal
    // stopped working, which is the fault this guard was written for.
    const asked_after: u64 = 2;
    if known != asked_after {
        return Err(format!(
            "{known} host(s) are known, having asked after {asked_after}: the \
             gateway, which answered on the wire, and the one an answer was \
             put to this kernel about. More than that means something was \
             believed that was never asked about"
        ));
    }
    // The address was volunteered back to the table with no question
    // outstanding, and had to be refused. A cache that believes what it is
    // already holding can be talked into keeping it after the host has gone.
    let refused = crate::record_string(&record, "unsolicited_refusal").unwrap_or_default();
    if refused != "not_asked_for" {
        return Err(format!(
            "an answer nobody asked for was offered to the table and it \
             refused with {refused:?}, where `not_asked_for` was expected. An \
             empty refusal means it was believed"
        ));
    }
    println!(
        "After the speech returned, the kernel was asked what it knows -- no \
         device borrowed, no frame read -- and answered with {recalled} for \
         the one host it was told about. Offered that same answer again with \
         nothing outstanding, it refused it as not_asked_for. The address \
         outlived the call that learned it."
    );
    Ok(())
}

fn verify_speech(transcript: &str, mac: &str) -> Result<(), String> {
    let mut seen = None;
    for line in transcript.lines() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let Ok(record) = json_parser::new(line).parse_record() else {
            continue;
        };
        if crate::record_string(&record, "event") != Some(speech_event) {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{speech_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let Some(record) = seen else {
        return Err(format!(
            "the kernel kept the device and never reported `{speech_event}`, \
             so nothing established that the device it kept can still be \
             reached"
        ));
    };

    let refusal = crate::record_string(&record, "refusal").unwrap_or_default();
    if !crate::record_bool(&record, "borrowed").unwrap_or(false) {
        return Err(format!(
            "the kept device could not be borrowed: `{refusal}`. It was \
             published by the call that opened it, so this is the publication \
             failing and not the bus"
        ));
    }
    if !crate::record_bool(&record, "sent").unwrap_or(false) {
        return Err("the device was borrowed and would not take a frame to send".to_string());
    }
    let sends = crate::record_u64(&record, "sends")
        .ok_or_else(|| format!("`{speech_event}` carried no `sends`"))?;
    if sends < 2 {
        return Err(format!(
            "only {sends} frame(s) were sent. One send cannot exercise waiting \
             for the frame buffer to come back, because nothing is \
             outstanding before it"
        ));
    }
    if !crate::record_bool(&record, "sent_again").unwrap_or(false) {
        return Err(
            "a later send refused. There is one frame buffer and one transmit \
             descriptor, so every send after the first reuses both, and a \
             refusal here is the device still holding them"
                .to_string(),
        );
    }
    let waited = crate::record_u64(&record, "waited")
        .ok_or_else(|| format!("`{speech_event}` carried no `waited`"))?;
    // Reported and not asserted. How long the device takes is the device's
    // business; what is checked is that every send went through. A run where
    // it waited for nothing is a run where the device kept up, which is not a
    // fault -- but it is worth saying, because then this run did not exercise
    // the wait and somebody reading a green result should know.
    if waited == 0 {
        println!(
            "Note: the device kept up with all {sends} sends and nothing \
             waited, so this run did not exercise the wait for the frame \
             buffer. Runs that do have spent 1,861 to 37,935 reads there."
        );
    } else {
        println!(
            "{sends} frames handed over back to back, and {waited} read(s) of \
             the used index spent waiting for the one frame buffer to come \
             back. Each of those is a frame that would have been overwritten \
             while the device was still reading it."
        );
    }

    let received = crate::record_u64(&record, "received")
        .ok_or_else(|| format!("`{speech_event}` carried no `received`"))?;
    if received == 0 {
        return Err(
            "the device sent a question and nothing came back. The backend \
             attached to this run answers one, so silence here is the \
             receive path and not the segment"
                .to_string(),
        );
    }
    // More frames than the queue has buffers. Deliberately a claim about this
    // driver and not about the segment: how many answers a backend chooses to
    // send is its business, but a queue that was never refilled could not
    // report a fifth frame however many were sent to it.
    const receive_buffers: u64 = 4;
    if received <= receive_buffers {
        return Err(format!(
            "only {received} frame(s) came back, which a queue of \
             {receive_buffers} buffers could hold without ever giving one \
             back. Nothing here establishes that a used buffer is returned to \
             the device"
        ));
    }
    let bytes = crate::record_u64(&record, "bytes")
        .ok_or_else(|| format!("`{speech_event}` carried no `bytes`"))?;
    if bytes == 0 {
        return Err("a frame was counted with no bytes in it".to_string());
    }
    // The answer itself: the hardware address of the host that was asked
    // about. A kernel that only counted frames could not report this, and a
    // stack cannot send a packet anywhere without it.
    let learned = crate::record_string(&record, "learned").unwrap_or_default();
    for (unusable, why) in [
        ("00:00:00:00:00:00", "no address at all"),
        (
            "ff:ff:ff:ff:ff:ff",
            "the broadcast address, which no host holds",
        ),
    ] {
        if learned == unusable {
            return Err(format!(
                "the segment was reported as having answered, and what was \
                 learned from it is {why}. Nothing can be sent to that"
            ));
        }
    }
    if learned == mac {
        return Err(format!(
            "what was learned from the segment is this interface's own \
             address {mac}, so the reply is this kernel's own question \
             coming back rather than an answer to it"
        ));
    }
    if !crate::record_bool(&record, "answered").unwrap_or(false) {
        return Err(format!(
            "{bytes} bytes came back, but not an answer to what was asked: \
             an ARP reply addressed to {mac}. A frame arriving is not the \
             segment answering -- a broadcast from somebody else would have \
             satisfied a byte count"
        ));
    }
    let polls = crate::record_u64(&record, "polls")
        .ok_or_else(|| format!("`{speech_event}` carried no `polls`"))?;
    if polls == 0 {
        return Err(
            "the device answered in no polls at all, which means the reply \
             was read before it was asked for"
                .to_string(),
        );
    }
    println!(
        "The kept device was borrowed by a later call, asked the segment who \
         holds the gateway's address {sends} times over, and read back \
         {received} frames in {polls} poll(s) -- the first of them an ARP \
         reply addressed to {mac}, in {bytes} bytes, naming {learned} as the \
         holder of the address that was asked about. More frames than the \
         receive queue has buffers, so buffers were returned to the device \
         and filled again. Nothing that opened the device was involved."
    );
    verify_question(transcript)?;
    verify_renewal(transcript)?;
    verify_clock(transcript)?;
    verify_expiry(transcript)?;
    verify_armed(transcript)?;
    verify_interrupts(transcript)?;
    verify_signals(transcript)?;
    verify_delivery(transcript)?;
    verify_address(transcript)?;
    verify_addressed(transcript)?;
    verify_recall(transcript, learned)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A transcript a passing run produces, with the surrounding boot lines a
    /// plain kernel actually writes: the check has to find its one line in
    /// amongst them, and ignore the rest rather than trip over them.
    fn good() -> String {
        format!(
            "{}\n{}\n{}\n{}\n",
            r#"{"schema":1,"event":"boot.ready","level":"info","framebuffer":true}"#,
            r#"{"schema":1,"event":"bootstrap_shell.ready","level":"info"}"#,
            r#"{"schema":1,"event":"kernel.network_device","level":"info","opened":true,"refusal":"","mac":"52:54:00:12:34:56","buffers":4,"kept":true}"#,
            r#"{"schema":1,"event":"kernel.network_device.speech","level":"info","borrowed":true,"refusal":"","sent":true,"sends":64,"received":64,"waited":2285,"sent_again":true,"bytes":64,"polls":777281,"learned":"52:55:0a:00:02:02","answered":true}
{"schema":1,"event":"kernel.network_device.recall","level":"info","borrowed":true,"refusal":"","known":2,"recalled":"52:55:0a:00:02:02","found":true,"unsolicited_refusal":"not_asked_for"}
{"schema":1,"event":"kernel.network_device.addressed","level":"info","unknown_refusal":"address_unknown","sent":true,"sent_bytes":42,"sent_refusal":"","asked_after_refusal":"10.0.2.77","answered":true,"answered_fiction":true}
{"schema":1,"event":"kernel.network_device.address","level":"info","held_before":false,"discovered":true,"discover_refusal":"","offered":"10.0.2.15","offer_refusal":"","claimed":true,"claim_refusal":"","granted":"10.0.2.15","granted_by":"10.0.2.2","held_after":true,"polls":2}
{"schema":1,"event":"kernel.network_device.delivery","level":"info","registered":2,"duplicate_refusal":"already_handled","read":8,"delivered":8,"unclaimed":0,"not_for_us":0,"unreadable":0,"resolution_seen":8,"resolution_questions":1,"question_put_to_us":true,"resolution_answers":1,"resolution_answers_refused":0,"resolution_answers_declined":0,"echo_questions":1,"ping_put_to_us":true,"echo_answers":1,"echo_answers_refused":0,"echo_answers_declined":0,"held_for_a_stranger":true,"waiting_now":2,"answer_put_to_us":true,"waited_for_an_address":1,"sent_after_waiting":1,"unsent_after_waiting":0,"internet_seen":0,"handler_reached_device":true}
{"schema":1,"event":"kernel.network_device.signals","level":"info","described":true,"before":1,"before_read":true,"after":1,"after_read":true,"again":0,"frames":1,"pin_asserted_afterwards":false,"pin_checked_afterwards":true}
{"schema":1,"event":"kernel.network_device.interrupts","level":"info","found":true,"pin":1,"line":11,"pin_disabled":false,"pin_asserted":true,"message_signalled":false,"message_signalled_extended":true,"wired":true,"possible":true}
{"schema":1,"event":"kernel.network_device.question","level":"info","asked":true,"why_unasked":"none","frames":1,"answered":true,"holder_matches_what_we_knew":true,"polls":2}
{"schema":1,"event":"kernel.network_device.renewal","level":"info","lease_seconds":86400,"lease_named":true,"moment_is_known":false,"moment":0,"asked":true,"to_a_known_server":true,"refusal":"none","acknowledged":true,"granted_again_for":86400,"polls":1268,"renewals":1}
{"schema":1,"event":"kernel.network_device.clock","level":"info","reading_available":true,"refused_before_arming":true,"refusals":2,"grants":54272,"before":0,"after":1,"advanced":true,"reads":54271,"ticks_a_second":99}
{"schema":1,"event":"kernel.network_device.expiry","level":"info","reading_available":true,"held_with_a_time":true,"waiting_before":2,"unknown_time_before":1,"longest_wait_before":0,"swept_early":0,"waited_ticks":101,"reads":7357024,"swept":1,"waiting_after":1,"longest_wait_after":0,"waits_for":100}
{"schema":1,"event":"kernel.network_device.armed","level":"info","published":true,"line":11,"unmasked":true,"serviced":1,"unreadable":0,"last_signal":1,"pin_asserted":false,"still_unmasked":true}"#,
        )
    }

    #[test]
    fn a_run_that_opened_the_device_passes() {
        assert_eq!(verify_transcript(&good()), Ok(()));
    }

    #[test]
    fn a_transcript_without_the_line_is_refused() {
        let without = good()
            .lines()
            .filter(|line| !line.contains(event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&without).unwrap_err();
        // Named for the likeliest cause, which is that the call was compiled
        // out: the line is written by a plain build, so its absence says more
        // about the build than about the bus.
        assert!(error.contains("compiled out"), "{error}");
    }

    #[test]
    fn a_refusal_is_reported_with_the_word_the_kernel_used() {
        let refused = good().replace(
            r#""opened":true,"refusal":"","mac":"52:54:00:12:34:56""#,
            r#""opened":false,"refusal":"mac_unknown","mac":"00:00:00:00:00:00""#,
        );
        let error = verify_transcript(&refused).unwrap_err();
        // The word itself, not a summary of it: `mac_unknown` is what the
        // kernel reported the first time this ran for real, and reading it is
        // what said which step to fix.
        assert!(error.contains("mac_unknown"), "{error}");
    }

    #[test]
    fn an_opened_device_with_no_address_is_refused() {
        let silent = good().replace("52:54:00:12:34:56", "00:00:00:00:00:00");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("published no address"), "{error}");
    }

    #[test]
    fn an_address_no_device_could_have_is_refused() {
        // The low bit of the first octet set, which marks a multicast address.
        // No device has one, so reading one back means the bytes were read
        // wrong -- and the six-octet shape alone would not have noticed.
        let wrong = good().replace("52:54:00", "53:54:00");
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(error.contains("multicast"), "{error}");
    }

    #[test]
    fn an_opened_device_with_nothing_to_receive_into_is_refused() {
        let empty = good().replace(r#""buffers":4"#, r#""buffers":0"#);
        let error = verify_transcript(&empty).unwrap_err();
        assert!(error.contains("cannot be spoken to"), "{error}");
    }

    #[test]
    fn a_device_reported_twice_is_refused() {
        let twice = format!("{}{}", good(), good());
        let error = verify_transcript(&twice).unwrap_err();
        assert!(error.contains("more than once"), "{error}");
    }

    #[test]
    fn a_device_and_a_refusal_together_are_refused() {
        // Both cannot be true of one attempt, and a record saying so is a
        // record that has stopped tracking what happened.
        let both = good().replace(r#""refusal":"""#, r#""refusal":"mac_unknown""#);
        let error = verify_transcript(&both).unwrap_err();
        assert!(error.contains("cannot both be true"), "{error}");
    }

    #[test]
    fn a_device_that_was_opened_and_not_kept_is_refused() {
        let dropped = good().replace(r#""kept":true"#, r#""kept":false"#);
        let error = verify_transcript(&dropped).unwrap_err();
        assert!(error.contains("did not keep it"), "{error}");
    }

    #[test]
    fn a_kept_device_that_is_never_spoken_to_is_refused() {
        let silent = good()
            .lines()
            .filter(|line| !line.contains(speech_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("can still be reached"), "{error}");
    }

    #[test]
    fn a_device_that_cannot_be_borrowed_back_is_refused() {
        let lost = good().replace(
            r#""borrowed":true,"refusal":"""#,
            r#""borrowed":false,"refusal":"absent""#,
        );
        let error = verify_transcript(&lost).unwrap_err();
        // Named for where the fault is: the call that opened the device is
        // the one that published it, so failing to borrow it back is that
        // publication and not the bus.
        assert!(error.contains("publication failing"), "{error}");
        assert!(error.contains("absent"), "{error}");
    }

    #[test]
    fn a_question_with_no_answer_is_refused() {
        let unanswered = good().replace(
            r#""received":64,"waited":2285,"sent_again":true,"bytes":64"#,
            r#""received":0,"waited":2285,"sent_again":true,"bytes":0"#,
        );
        let error = verify_transcript(&unanswered).unwrap_err();
        assert!(error.contains("nothing came back"), "{error}");
    }

    #[test]
    fn a_frame_that_is_not_the_answer_is_refused() {
        // The guard this one exists for: bytes arrived, so every count-based
        // check passes, and what arrived is not an answer to anything.
        let other = good().replace(r#""answered":true"#, r#""answered":false"#);
        let error = verify_transcript(&other).unwrap_err();
        assert!(error.contains("not an answer to what was asked"), "{error}");
        assert!(error.contains("52:54:00:12:34:56"), "{error}");
    }

    #[test]
    fn an_answer_that_arrived_before_it_was_asked_for_is_refused() {
        let impossible = good().replace(r#""polls":777281"#, r#""polls":0"#);
        let error = verify_transcript(&impossible).unwrap_err();
        assert!(error.contains("before it was asked for"), "{error}");
    }

    #[test]
    fn speech_reported_twice_is_refused() {
        let twice = format!("{}{}", good(), good());
        let error = verify_transcript(&twice).unwrap_err();
        // The device line is doubled too and is checked first, so this says
        // only that doubling is caught -- which both guards do.
        assert!(error.contains("more than once"), "{error}");
    }

    #[test]
    fn a_single_send_does_not_establish_the_wait() {
        let once = good().replace(r#""sends":64"#, r#""sends":1"#);
        let error = verify_transcript(&once).unwrap_err();
        assert!(error.contains("cannot exercise waiting"), "{error}");
    }

    #[test]
    fn a_later_send_that_refused_is_refused() {
        let stuck = good().replace(r#""sent_again":true"#, r#""sent_again":false"#);
        let error = verify_transcript(&stuck).unwrap_err();
        assert!(error.contains("still holding them"), "{error}");
    }

    #[test]
    fn a_run_where_nothing_waited_still_passes_and_says_so() {
        // Not a fault: the device kept up. But a green result that did not
        // exercise the wait should not read like one that did.
        let kept_up = good().replace(r#""waited":2285"#, r#""waited":0"#);
        assert_eq!(verify_transcript(&kept_up), Ok(()));
    }

    #[test]
    fn frames_a_queue_could_hold_without_refilling_are_refused() {
        // Four buffers, four frames: nothing here says a used buffer was ever
        // handed back, whatever the sender did.
        let shallow = good().replace(r#""received":64"#, r#""received":4"#);
        let error = verify_transcript(&shallow).unwrap_err();
        assert!(error.contains("without ever giving one back"), "{error}");
    }

    #[test]
    fn a_counted_frame_with_no_bytes_is_refused() {
        let empty = good().replace(r#""bytes":64"#, r#""bytes":0"#);
        let error = verify_transcript(&empty).unwrap_err();
        assert!(error.contains("no bytes in it"), "{error}");
    }

    #[test]
    fn an_address_nothing_can_be_sent_to_is_refused() {
        for (learned, expected) in [
            ("00:00:00:00:00:00", "no address at all"),
            ("ff:ff:ff:ff:ff:ff", "the broadcast address"),
        ] {
            let bad = good().replace("52:55:0a:00:02:02", learned);
            let error = verify_transcript(&bad).unwrap_err();
            assert!(error.contains(expected), "{learned}: {error}");
        }
    }

    #[test]
    fn learning_this_interfaces_own_address_is_refused() {
        // The shape a loopback or a reflected question would take: the answer
        // names us, so nothing was learned about anybody else.
        let mirror = good().replace(
            r#""learned":"52:55:0a:00:02:02""#,
            r#""learned":"52:54:00:12:34:56""#,
        );
        let error = verify_transcript(&mirror).unwrap_err();
        assert!(error.contains("own question coming back"), "{error}");
    }

    #[test]
    fn a_transcript_with_no_recall_is_refused() {
        let silent: String = good()
            .lines()
            .filter(|line| !line.contains(recall_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(
            error.contains("nothing established that it kept it"),
            "{error}"
        );
    }

    #[test]
    fn an_address_learned_and_then_not_held_is_refused() {
        // The failure this whole brick is about: the answer arrived, was read,
        // and was gone by the time anybody asked.
        let forgotten = good().replace(
            r#""known":2,"recalled":"52:55:0a:00:02:02","found":true"#,
            r#""known":0,"recalled":"00:00:00:00:00:00","found":false"#,
        );
        let error = verify_transcript(&forgotten).unwrap_err();
        assert!(error.contains("this is the keeping of it"), "{error}");
    }

    #[test]
    fn recalling_an_address_other_than_the_one_learned_is_refused() {
        let wrong = good().replace(
            r#""recalled":"52:55:0a:00:02:02""#,
            r#""recalled":"aa:bb:cc:dd:ee:ff""#,
        );
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(error.contains("is not the address of the host"), "{error}");
    }

    #[test]
    fn knowing_more_hosts_than_were_asked_about_is_refused() {
        // Two questions were asked after and two hosts answered. A third in the
        // table is one that was believed without being asked about, which is
        // `learn`'s `not_asked_for` refusal having stopped working.
        let extra = good().replace(r#""known":2"#, r#""known":3"#);
        let error = verify_transcript(&extra).unwrap_err();
        assert!(error.contains("never asked about"), "{error}");
    }

    #[test]
    fn a_table_that_believes_an_unsolicited_answer_is_refused() {
        for (refusal, hint) in [("", "means it was believed"), ("busy", "was expected")] {
            let credulous = good().replace(
                r#""unsolicited_refusal":"not_asked_for""#,
                &format!(r#""unsolicited_refusal":"{refusal}""#),
            );
            let error = verify_transcript(&credulous).unwrap_err();
            assert!(error.contains(hint), "{refusal:?}: {error}");
        }
    }

    #[test]
    fn a_table_that_cannot_be_borrowed_after_the_speech_is_refused() {
        let held = good().replace(
            r#""event":"kernel.network_device.recall","level":"info","borrowed":true,"refusal":""#,
            r#""event":"kernel.network_device.recall","level":"info","borrowed":false,"refusal":"busy"#,
        );
        let error = verify_transcript(&held).unwrap_err();
        assert!(error.contains("not contention"), "{error}");
    }

    #[test]
    fn a_transcript_with_no_addressed_send_is_refused() {
        let silent: String = good()
            .lines()
            .filter(|line| !line.contains(addressed_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("carried no"), "{error}");
    }

    #[test]
    fn sending_to_a_host_that_was_never_learned_must_refuse() {
        // The failure this brick exists to prevent: a frame going out to
        // whatever six bytes happened to be lying around.
        let credulous = good().replace(
            r#""unknown_refusal":"address_unknown""#,
            r#""unknown_refusal":"""#,
        );
        let error = verify_transcript(&credulous).unwrap_err();
        assert!(error.contains("does not have"), "{error}");
    }

    #[test]
    fn refusing_for_the_wrong_reason_is_refused() {
        // `no_device` would mean the device was borrowed and refused, which
        // is not the same claim as the address not being known.
        let wrong = good().replace(
            r#""unknown_refusal":"address_unknown""#,
            r#""unknown_refusal":"no_device""#,
        );
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(
            error.contains("where `address_unknown` was expected"),
            "{error}"
        );
    }

    #[test]
    fn a_lookup_that_fails_for_a_host_in_the_table_is_refused() {
        let unsent = good().replace(
            r#""sent":true,"sent_bytes":42,"sent_refusal":""#,
            r#""sent":false,"sent_bytes":0,"sent_refusal":"address_unknown"#,
        );
        let error = verify_transcript(&unsent).unwrap_err();
        assert!(error.contains("the lookup is what failed"), "{error}");
    }

    #[test]
    fn a_frame_reported_longer_than_its_contents_is_refused() {
        for length in ["64", "1522", "41"] {
            let padded = good().replace(r#""sent_bytes":42"#, &format!(r#""sent_bytes":{length}"#));
            let error = verify_transcript(&padded).unwrap_err();
            assert!(error.contains("somebody else's bytes"), "{length}: {error}");
        }
    }

    #[test]
    fn a_frame_addressed_by_lookup_that_goes_unanswered_is_refused() {
        let quiet = good().replace(
            r#""answered":true,"answered_fiction":true"#,
            r#""answered":false,"answered_fiction":true"#,
        );
        let error = verify_transcript(&quiet).unwrap_err();
        assert!(error.contains("a silence here is the frame"), "{error}");
    }

    #[test]
    fn the_control_becoming_meaningful_asks_for_the_check_to_change() {
        // Not a kernel failure: it is the better outcome, and the message says
        // so. Pinned so that nobody reads the resulting red as a regression.
        let honouring = good().replace(r#""answered_fiction":true"#, r#""answered_fiction":false"#);
        let error = verify_transcript(&honouring).unwrap_err();
        assert!(error.contains("do not change the kernel"), "{error}");
        assert!(error.contains("better outcome"), "{error}");
    }

    #[test]
    fn a_refusal_that_records_no_question_is_refused() {
        // Removing the line that records it changed no live result until the
        // transcript carried this field. The check is the only thing that
        // makes that line load-bearing.
        for left in ["0.0.0.0", "10.0.2.2"] {
            let dead_end = good().replace(
                r#""asked_after_refusal":"10.0.2.77""#,
                &format!(r#""asked_after_refusal":"{left}""#),
            );
            let error = verify_transcript(&dead_end).unwrap_err();
            assert!(
                error.contains("the advice would be a dead end"),
                "{left}: {error}"
            );
        }
    }

    #[test]
    fn a_transcript_with_no_address_exchange_is_refused() {
        let silent: String = good()
            .lines()
            .filter(|line| !line.contains(address_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("carried no"), "{error}");
    }

    #[test]
    fn holding_an_address_before_asking_is_refused() {
        // A kernel that already held one would be proving nothing by then
        // being given it.
        let assumed = good().replace(r#""held_before":false"#, r#""held_before":true"#);
        let error = verify_transcript(&assumed).unwrap_err();
        assert!(error.contains("establishes nothing about where"), "{error}");
    }

    #[test]
    fn an_offer_that_is_never_acknowledged_is_refused() {
        // The real failure mode this guards: a host that starts using an
        // offered address has taken one that was never given it.
        let unacknowledged = good().replace(
            r#""granted":"10.0.2.15","granted_by":"10.0.2.2","held_after":true"#,
            r#""granted":"0.0.0.0","granted_by":"0.0.0.0","held_after":false"#,
        );
        let error = verify_transcript(&unacknowledged).unwrap_err();
        assert!(error.contains("An offer is not a grant"), "{error}");
    }

    #[test]
    fn being_granted_an_address_other_than_the_one_offered_is_refused() {
        let swapped = good().replace(r#""granted":"10.0.2.15""#, r#""granted":"10.0.2.99""#);
        let error = verify_transcript(&swapped).unwrap_err();
        assert!(error.contains("somebody else's"), "{error}");
    }

    #[test]
    fn a_grant_with_no_grantor_is_refused() {
        // A renewal has to go back to the server that granted it.
        let anonymous = good().replace(r#""granted_by":"10.0.2.2""#, r#""granted_by":"0.0.0.0""#);
        let error = verify_transcript(&anonymous).unwrap_err();
        assert!(error.contains("can never be renewed"), "{error}");
    }

    #[test]
    fn an_acknowledged_address_that_is_not_held_is_refused() {
        let dropped = good().replace(r#""held_after":true"#, r#""held_after":false"#);
        let error = verify_transcript(&dropped).unwrap_err();
        assert!(error.contains("sends from nothing"), "{error}");
    }

    #[test]
    fn nothing_offered_is_refused_with_the_reason() {
        let quiet = good().replace(
            r#""offered":"10.0.2.15","offer_refusal":""#,
            r#""offered":"0.0.0.0","offer_refusal":"nothing_offered"#,
        );
        let error = verify_transcript(&quiet).unwrap_err();
        assert!(error.contains("nothing_offered"), "{error}");
    }

    #[test]
    fn a_transcript_with_no_dispatch_is_refused() {
        let silent: String = good()
            .lines()
            .filter(|line| !line.contains(delivery_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("carried no"), "{error}");
    }

    #[test]
    fn two_handlers_for_one_protocol_must_be_refused() {
        let ambiguous = good().replace(
            r#""duplicate_refusal":"already_handled""#,
            r#""duplicate_refusal":"""#,
        );
        let error = verify_transcript(&ambiguous).unwrap_err();
        assert!(error.contains("whatever the table's order"), "{error}");
    }

    #[test]
    fn a_frame_read_and_counted_nowhere_is_refused() {
        // Dropped quietly is the failure: the frame arrived, nothing happened
        // to it, and no count moved.
        let lost = good().replace(r#""read":8,"delivered":8"#, r#""read":8,"delivered":6"#);
        let error = verify_transcript(&lost).unwrap_err();
        assert!(error.contains("dropped quietly"), "{error}");
    }

    #[test]
    fn the_dispatchers_count_disagreeing_with_the_handlers_is_refused() {
        // One is what was decided, the other is what happened.
        let phantom = good().replace(r#""resolution_seen":8"#, r#""resolution_seen":7"#);
        let error = verify_transcript(&phantom).unwrap_err();
        assert!(
            error.contains("recorded as delivered and never handed over"),
            "{error}"
        );
    }

    #[test]
    fn frames_read_that_reach_no_handler_are_refused() {
        let none = good().replace(
            r#""delivered":8,"unclaimed":0,"not_for_us":0,"unreadable":0,"resolution_seen":8"#,
            r#""delivered":0,"unclaimed":8,"not_for_us":0,"unreadable":0,"resolution_seen":0"#,
        );
        let error = verify_transcript(&none).unwrap_err();
        assert!(error.contains("none reached a handler"), "{error}");
    }

    #[test]
    fn a_handler_that_cannot_borrow_the_device_is_refused() {
        // The control that fired: dispatching inside the borrow leaves every
        // other number looking right.
        let nested = good().replace(
            r#""handler_reached_device":true"#,
            r#""handler_reached_device":false"#,
        );
        let error = verify_transcript(&nested).unwrap_err();
        assert!(error.contains("refused by its own dispatcher"), "{error}");
        assert!(
            error.contains("every other number here looks right"),
            "{error}"
        );
    }

    #[test]
    fn registering_fewer_protocols_than_were_asked_for_is_refused() {
        let short = good().replace(r#""registered":2"#, r#""registered":1"#);
        let error = verify_transcript(&short).unwrap_err();
        assert!(error.contains("where two were registered"), "{error}");
    }

    #[test]
    fn a_transcript_with_no_signal_reading_is_refused() {
        let silent: String = good()
            .lines()
            .filter(|line| !line.contains(signal_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("carried no"), "{error}");
    }

    #[test]
    fn a_device_describing_no_status_byte_is_refused() {
        let absent = good().replace(r#""described":true"#, r#""described":false"#);
        let error = verify_transcript(&absent).unwrap_err();
        assert!(
            error.contains("decoding was of something that is not there"),
            "{error}"
        );
    }

    #[test]
    fn a_status_byte_that_cannot_be_read_is_refused() {
        for field in [r#""before_read":true"#, r#""after_read":true"#] {
            let unreadable = good().replace(field, &field.replace("true", "false"));
            let error = verify_transcript(&unreadable).unwrap_err();
            assert!(
                error.contains("the region and not the device"),
                "{field}: {error}"
            );
        }
    }

    #[test]
    fn a_queue_advancing_without_a_signal_is_refused() {
        // Measured: with nothing sent and nothing received, `after` is 0. So
        // a zero here alongside a frame means the device stopped signalling.
        // Qualified by its neighbour: the clock record carries an `after` too,
        // and an unqualified replacement rewrites both and fails the wrong
        // guard. Two records sharing a field name is exactly how a fixture
        // edit lands somewhere it was not aimed.
        let quiet = good().replace(
            r#""after":1,"after_read":true"#,
            r#""after":0,"after_read":true"#,
        );
        let error = verify_transcript(&quiet).unwrap_err();
        assert!(error.contains("either it does not signal"), "{error}");
    }

    #[test]
    fn no_signal_before_anything_was_asked_is_refused() {
        // This is where the evidence lives that the device has been signalling
        // all along and nothing ever read it.
        let fresh = good().replace(r#""before":1"#, r#""before":0"#);
        let error = verify_transcript(&fresh).unwrap_err();
        assert!(error.contains("signalling all along"), "{error}");
    }

    #[test]
    fn a_status_byte_that_does_not_clear_on_read_is_refused() {
        let sticky = good().replace(r#""again":0"#, r#""again":1"#);
        let error = verify_transcript(&sticky).unwrap_err();
        assert!(
            error.contains("a lie about when the signal happened"),
            "{error}"
        );
    }

    #[test]
    fn a_signal_with_no_frame_to_attribute_it_to_is_refused() {
        let nothing = good().replace(r#""again":0,"frames":1"#, r#""again":0,"frames":0"#);
        let error = verify_transcript(&nothing).unwrap_err();
        assert!(error.contains("cannot be attributed"), "{error}");
    }

    #[test]
    fn a_transcript_with_no_interrupt_reading_is_refused() {
        let silent: String = good()
            .lines()
            .filter(|line| !line.contains(interrupt_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("carried no"), "{error}");
    }

    #[test]
    fn a_device_absent_from_the_bus_is_refused() {
        let gone = good().replace(r#""found":true,"pin":1"#, r#""found":false,"pin":1"#);
        let error = verify_transcript(&gone).unwrap_err();
        assert!(
            error.contains("the rest of this transcript drove it"),
            "{error}"
        );
    }

    #[test]
    fn a_device_that_cannot_deliver_an_interrupt_at_all_is_refused() {
        let hopeless = good().replace(r#""possible":true"#, r#""possible":false"#);
        let error = verify_transcript(&hopeless).unwrap_err();
        assert!(error.contains("would go unused"), "{error}");
    }

    #[test]
    fn a_pin_and_line_read_from_the_wrong_halves_are_refused() {
        // Measured live: pin 1 on line 11. Read the halves the wrong way round
        // and that becomes pin 11, which is not a pin at all.
        let swapped = good().replace(r#""pin":1,"line":11"#, r#""pin":11,"line":1"#);
        let error = verify_transcript(&swapped).unwrap_err();
        assert!(error.contains("A pin is 1 to 4"), "{error}");

        let unassigned = good().replace(r#""pin":1,"line":11"#, r#""pin":1,"line":255"#);
        let error = verify_transcript(&unassigned).unwrap_err();
        assert!(error.contains("firmware did not assign"), "{error}");
    }

    #[test]
    fn a_wired_function_forbidden_from_using_its_pin_is_refused() {
        let muzzled = good().replace(r#""pin_disabled":false"#, r#""pin_disabled":true"#);
        let error = verify_transcript(&muzzled).unwrap_err();
        assert!(error.contains("will never be asserted"), "{error}");
    }

    #[test]
    fn a_pin_still_asserted_after_the_status_byte_was_read_is_refused() {
        // THE control: with every status read suppressed the pin stays up, and
        // with them in place it goes down. So reading the byte is what lowers
        // the line, and this guard is what notices if that stops being true.
        let stuck = good().replace(
            r#""pin_asserted_afterwards":false"#,
            r#""pin_asserted_afterwards":true"#,
        );
        let error = verify_transcript(&stuck).unwrap_err();
        assert!(error.contains("re-enter forever"), "{error}");
    }

    #[test]
    fn a_pin_not_checked_afterwards_does_not_fail_the_acknowledgement_guard() {
        // The guard asks a question about the pin. If the pin could not be
        // read at all there is no answer, and inventing one -- in either
        // direction -- would be worse than having none.
        let unchecked = good()
            .replace(
                r#""pin_asserted_afterwards":false"#,
                r#""pin_asserted_afterwards":true"#,
            )
            .replace(
                r#""pin_checked_afterwards":true"#,
                r#""pin_checked_afterwards":false"#,
            );
        assert!(verify_transcript(&unchecked).is_ok());
    }

    #[test]
    fn a_transcript_with_no_arming_is_refused() {
        let silent: String = good()
            .lines()
            .filter(|line| !line.contains(armed_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("carried no"), "{error}");
    }

    #[test]
    fn a_handler_never_given_what_it_needs_is_refused() {
        let unpublished = good().replace(
            r#""published":true,"line":11"#,
            r#""published":false,"line":11"#,
        );
        let error = verify_transcript(&unpublished).unwrap_err();
        assert!(
            error.contains("no line should have been unmasked"),
            "{error}"
        );
    }

    #[test]
    fn a_line_that_did_not_actually_open_is_refused() {
        // Controlled live: unmask the slave bit and leave the cascade closed,
        // and the read-back catches it before anything runs.
        let shut = good().replace(r#""unmasked":true"#, r#""unmasked":false"#);
        let error = verify_transcript(&shut).unwrap_err();
        assert!(error.contains("cascade left"), "{error}");
    }

    #[test]
    fn an_unmasked_line_that_delivered_nothing_is_refused() {
        // Controlled live: publish but never unmask, and serviced stays 0 with
        // the pin still asserted. So a 0 here with the line open is a failure
        // of delivery, not of arming.
        let quiet = good().replace(r#""serviced":1"#, r#""serviced":0"#);
        let error = verify_transcript(&quiet).unwrap_err();
        assert!(error.contains("Nothing was delivered"), "{error}");
    }

    #[test]
    fn a_service_that_could_not_read_the_status_byte_is_refused() {
        let blind = good().replace(r#""unreadable":0"#, r#""unreadable":1"#);
        let error = verify_transcript(&blind).unwrap_err();
        assert!(error.contains("has not acknowledged anything"), "{error}");
    }

    #[test]
    fn a_handler_that_ran_without_the_device_asking_is_refused() {
        let unasked = good().replace(r#""last_signal":1"#, r#""last_signal":0"#);
        let error = verify_transcript(&unasked).unwrap_err();
        assert!(error.contains("without the device having asked"), "{error}");
    }

    #[test]
    fn a_pin_left_asserted_by_the_handler_is_refused() {
        // THE control of this commit: with the status read removed the kernel
        // never gets past the interrupt and the run dies on its deadline. This
        // guard is what notices if that protection is ever lost.
        let stuck = good().replace(
            r#""pin_asserted":false,"still_unmasked":true"#,
            r#""pin_asserted":true,"still_unmasked":true"#,
        );
        let error = verify_transcript(&stuck).unwrap_err();
        assert!(error.contains("re-enters forever"), "{error}");
    }

    #[test]
    fn a_line_masked_again_afterwards_is_refused() {
        let revoked = good().replace(r#""still_unmasked":true"#, r#""still_unmasked":false"#);
        let error = verify_transcript(&revoked).unwrap_err();
        assert!(error.contains("revoked this line"), "{error}");
    }

    #[test]
    fn a_question_the_dispatcher_never_accepted_is_refused() {
        let ignored = good().replace(
            r#""question_put_to_us":true"#,
            r#""question_put_to_us":false"#,
        );
        let error = verify_transcript(&ignored).unwrap_err();
        assert!(error.contains("would go unexercised"), "{error}");
    }

    #[test]
    fn a_question_not_read_as_one_is_refused() {
        let unread = good().replace(r#""resolution_questions":1"#, r#""resolution_questions":0"#);
        let error = verify_transcript(&unread).unwrap_err();
        assert!(error.contains("was not read as one"), "{error}");
    }

    #[test]
    fn a_question_about_our_own_address_that_went_unanswered_is_refused() {
        // Controlled live: ask about an address this kernel does not hold and
        // answers stays 0 with declined 1. So a 0 here, with nothing declined,
        // is the answering path failing on a question that was about us.
        let silent = good().replace(r#""resolution_answers":1"#, r#""resolution_answers":0"#);
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("can discover this machine"), "{error}");
    }

    #[test]
    fn an_answer_the_device_would_not_send_is_refused() {
        let stuck = good().replace(
            r#""resolution_answers_refused":0"#,
            r#""resolution_answers_refused":1"#,
        );
        let error = verify_transcript(&stuck).unwrap_err();
        assert!(error.contains("never left the machine"), "{error}");
    }

    #[test]
    fn a_question_about_our_own_address_that_was_declined_is_refused() {
        // Controlled live: this is exactly what asking about somebody else's
        // address produces, which is correct. Here the question was about ours,
        // so declining it is the fault.
        let declined = good().replace(
            r#""resolution_answers_declined":0"#,
            r#""resolution_answers_declined":1"#,
        );
        let error = verify_transcript(&declined).unwrap_err();
        assert!(error.contains("refusing to claim an address"), "{error}");
    }

    #[test]
    fn a_ping_the_dispatcher_never_accepted_is_refused() {
        let ignored = good().replace(r#""ping_put_to_us":true"#, r#""ping_put_to_us":false"#);
        let error = verify_transcript(&ignored).unwrap_err();
        assert!(error.contains("had nothing to answer"), "{error}");
    }

    #[test]
    fn a_ping_not_read_as_one_is_refused() {
        let unread = good().replace(r#""echo_questions":1"#, r#""echo_questions":0"#);
        let error = verify_transcript(&unread).unwrap_err();
        assert!(error.contains("was not read as one"), "{error}");
    }

    #[test]
    fn a_ping_that_went_unanswered_is_refused() {
        let silent = good().replace(r#""echo_answers":1"#, r#""echo_answers":0"#);
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("does not answer a ping"), "{error}");
    }

    #[test]
    fn an_echo_that_could_not_be_sent_is_refused() {
        // Measured: this is what a ping from a host the kernel has never heard
        // of produces -- the answer is built and there is nowhere to send it.
        let stuck = good().replace(r#""echo_answers_refused":0"#, r#""echo_answers_refused":1"#);
        let error = verify_transcript(&stuck).unwrap_err();
        assert!(error.contains("has yet to ask"), "{error}");
    }

    #[test]
    fn a_ping_that_was_declined_is_refused() {
        // Measured: a corrupt body under a good header, and a packet addressed
        // elsewhere, both land here. Correct in both cases -- and a fault for a
        // sound ping addressed to us, which is what this transcript holds.
        let declined = good().replace(
            r#""echo_answers_declined":0"#,
            r#""echo_answers_declined":1"#,
        );
        let error = verify_transcript(&declined).unwrap_err();
        assert!(error.contains("own sum is wrong"), "{error}");
    }

    #[test]
    fn a_packet_to_a_stranger_that_was_not_held_is_refused() {
        // Controlled live: remove the hold and this is what the transcript
        // says -- the answer still arrives and nothing is left to send.
        let dropped = good().replace(
            r#""held_for_a_stranger":true"#,
            r#""held_for_a_stranger":false"#,
        );
        let error = verify_transcript(&dropped).unwrap_err();
        assert!(
            error.contains("behaviour this is meant to replace"),
            "{error}"
        );
    }

    #[test]
    fn a_release_path_with_no_answer_to_trigger_it_is_refused() {
        let unanswered =
            good().replace(r#""answer_put_to_us":true"#, r#""answer_put_to_us":false"#);
        let error = verify_transcript(&unanswered).unwrap_err();
        assert!(error.contains("would read as working"), "{error}");
    }

    #[test]
    fn an_address_learned_with_nothing_waiting_for_it_is_refused() {
        // Measured before the answer was injected: the hold worked and this
        // was 0, because holding and releasing are separate halves.
        let nothing = good().replace(
            r#""waited_for_an_address":1"#,
            r#""waited_for_an_address":0"#,
        );
        let error = verify_transcript(&nothing).unwrap_err();
        assert!(error.contains("takes the packet back out"), "{error}");
    }

    #[test]
    fn a_packet_taken_out_and_never_sent_is_refused() {
        let lost = good().replace(r#""sent_after_waiting":1"#, r#""sent_after_waiting":0"#);
        let error = verify_transcript(&lost).unwrap_err();
        assert!(
            error.contains("one taken and not sent is one lost"),
            "{error}"
        );
    }

    #[test]
    fn a_packet_refused_after_its_address_was_learned_is_refused() {
        let stuck = good().replace(r#""unsent_after_waiting":0"#, r#""unsent_after_waiting":1"#);
        let error = verify_transcript(&stuck).unwrap_err();
        assert!(error.contains("everything it needed"), "{error}");
    }

    #[test]
    fn a_transcript_with_no_clock_reading_is_refused() {
        let silent: String = good()
            .lines()
            .filter(|line| !line.contains(clock_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("carried no"), "{error}");
    }

    #[test]
    fn a_tick_that_never_advanced_is_refused() {
        let frozen = good().replace(
            r#""after":1,"advanced":true"#,
            r#""after":0,"advanced":false"#,
        );
        let error = verify_transcript(&frozen).unwrap_err();
        assert!(error.contains("no clock is running"), "{error}");
    }

    #[test]
    fn a_tick_claimed_to_advance_without_moving_is_refused() {
        // The flag and the numbers are checked against each other, so a claim
        // the values do not support is caught.
        let lying = good().replace(
            r#""after":1,"advanced":true"#,
            r#""after":0,"advanced":true"#,
        );
        let error = verify_transcript(&lying).unwrap_err();
        assert!(error.contains("no clock is running"), "{error}");
    }

    #[test]
    fn a_timer_programmed_for_no_ticks_a_second_is_refused() {
        let still = good().replace(r#""ticks_a_second":99"#, r#""ticks_a_second":0"#);
        let error = verify_transcript(&still).unwrap_err();
        assert!(error.contains("stands for no span of time"), "{error}");
    }

    #[test]
    fn a_transcript_with_no_expiry_reading_is_refused() {
        let silent: String = good()
            .lines()
            .filter(|line| !line.contains(expiry_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("carried no"), "{error}");
    }

    #[test]
    fn an_expiry_with_nothing_waiting_is_refused() {
        // Otherwise sweeping an empty table passes for working expiry.
        let empty = good().replace(r#""waiting_before":2"#, r#""waiting_before":0"#);
        let error = verify_transcript(&empty).unwrap_err();
        assert!(error.contains("measures nothing"), "{error}");
    }

    #[test]
    fn an_early_sweep_that_freed_something_is_refused() {
        // Controlled live by taking the clock out of the comparison: the packet
        // is then dropped at one tick old against a budget of a hundred.
        let eager = good().replace(r#""swept_early":0"#, r#""swept_early":1"#);
        let error = verify_transcript(&eager).unwrap_err();
        assert!(error.contains("drop wearing an expiry's name"), "{error}");
    }

    #[test]
    fn an_expiry_measured_before_the_budget_elapsed_is_refused() {
        let hasty = good().replace(r#""waited_ticks":101"#, r#""waited_ticks":100"#);
        let error = verify_transcript(&hasty).unwrap_err();
        assert!(error.contains("proves nothing either way"), "{error}");
    }

    #[test]
    fn a_packet_that_waited_out_and_was_kept_is_refused() {
        // Controlled live by freezing the clock the sweep reads: the packet
        // keeps its slot for the whole of boot though 101 ticks passed.
        let kept = good()
            .replace(r#""swept":1"#, r#""swept":0"#)
            .replace(r#""waiting_after":0"#, r#""waiting_after":1"#);
        let error = verify_transcript(&kept).unwrap_err();
        assert!(error.contains("whole of boot"), "{error}");
    }

    #[test]
    fn giving_up_on_more_than_was_waiting_is_refused() {
        let extra = good().replace(r#""swept":1"#, r#""swept":3"#);
        let error = verify_transcript(&extra).unwrap_err();
        // Caught by the stronger guard that came with the unmeasurable-age
        // fix: giving up on more than was waiting necessarily means giving up
        // on more than had an age.
        assert!(error.contains("against an age nobody read"), "{error}");
    }

    #[test]
    fn slots_that_do_not_add_up_are_refused() {
        // The three counts are checked against each other, so a slot that went
        // missing or appeared from nowhere is caught even when each number
        // looks reasonable alone.
        let lost = good().replace(r#""waiting_before":2"#, r#""waiting_before":4"#);
        let error = verify_transcript(&lost).unwrap_err();
        assert!(
            error.contains("went missing or appeared from nowhere"),
            "{error}"
        );
    }

    #[test]
    fn a_clock_with_no_reading_available_is_refused() {
        let none = good().replace(
            r#""reading_available":true,"refused"#,
            r#""reading_available":false,"refused"#,
        );
        let error = verify_transcript(&none).unwrap_err();
        assert!(error.contains("no clock reading could be taken"), "{error}");
    }

    #[test]
    fn a_reader_that_never_refused_anything_is_refused() {
        // The control for the whole design. A reader that always answers hands
        // back 0 during bring-up -- not a clock standing at zero but no clock
        // at all -- and that is what made a packet held moments earlier look
        // ancient enough to drop.
        let always = good()
            .replace(
                r#""refused_before_arming":true"#,
                r#""refused_before_arming":false"#,
            )
            .replace(r#""refusals":2"#, r#""refusals":0"#);
        let error = verify_transcript(&always).unwrap_err();
        assert!(
            error.contains("indistinguishable from the real thing"),
            "{error}"
        );
    }

    #[test]
    fn a_refusal_count_of_zero_is_refused_even_when_the_flag_says_otherwise() {
        // The flag and the count are checked against each other.
        let lying = good().replace(r#""refusals":2"#, r#""refusals":0"#);
        let error = verify_transcript(&lying).unwrap_err();
        assert!(
            error.contains("indistinguishable from the real thing"),
            "{error}"
        );
    }

    #[test]
    fn a_reader_that_granted_nothing_is_refused() {
        let never = good().replace(r#""grants":54272"#, r#""grants":0"#);
        let error = verify_transcript(&never).unwrap_err();
        assert!(
            error.contains("no clock reading was ever granted"),
            "{error}"
        );
    }

    #[test]
    fn an_expiry_with_nothing_held_at_a_knowable_time_is_refused() {
        let ageless = good().replace(r#""held_with_a_time":true"#, r#""held_with_a_time":false"#);
        let error = verify_transcript(&ageless).unwrap_err();
        assert!(error.contains("knowable age"), "{error}");
    }

    #[test]
    fn an_expiry_that_reached_an_unmeasurable_packet_is_refused() {
        // The one held before the timer was armed must survive the sweep. If
        // it does not, something gave it an age nobody read -- which is the
        // bug this whole record exists to catch.
        let reached = good()
            .replace(r#""swept":1"#, r#""swept":2"#)
            .replace(r#""waiting_after":1"#, r#""waiting_after":0"#);
        let error = verify_transcript(&reached).unwrap_err();
        assert!(error.contains("age nobody read"), "{error}");
    }

    #[test]
    fn a_run_where_everything_had_a_knowable_age_is_refused() {
        // The control's own signature. A reader that fabricates a time instead
        // of refusing makes both the unknown count and the sweep consistent
        // with each other, so only this cross-check catches it.
        let lying = good().replace(r#""unknown_time_before":1"#, r#""unknown_time_before":0"#);
        let error = verify_transcript(&lying).unwrap_err();
        assert!(error.contains("before the timer is armed"), "{error}");
    }

    /// A transcript of the idle probe, as the live run writes it.
    fn good_idle() -> String {
        concat!(
            r#"{"schema":1,"event":"bootstrap_shell.ready","level":"info","input":"interrupt_ps2_set_1"}"#,
            "\n",
            r#"{"schema":1,"event":"bootstrap_shell.firewall.rule","level":"info","when":"opening","at":0,"allows":true,"protocol":1,"to_port":null,"from":"10.0.2.0","from_prefix":24}"#,
            "\n",
            r#"{"schema":1,"event":"bootstrap_shell.firewall.rule","level":"info","when":"opening","at":1,"allows":true,"protocol":17,"to_port":68,"from":null,"from_prefix":null}"#,
            "\n",
            r#"{"schema":1,"event":"bootstrap_shell.firewall.rule","level":"info","when":"asked","at":0,"allows":true,"protocol":1,"to_port":null,"from":"10.0.2.0","from_prefix":24}"#,
            "\n",
            r#"{"schema":1,"event":"bootstrap_shell.firewall.rule","level":"info","when":"asked","at":1,"allows":true,"protocol":17,"to_port":68,"from":null,"from_prefix":null}"#,
            "\n",
            r#"{"schema":1,"event":"bootstrap_shell.firewall.surface","level":"info","rules_before":2,"added":true,"as_typed":true,"unread_changed_nothing":true,"forgotten":true,"default_opened":true,"default_closed_again":true,"as_found":true,"every_one":true}"#,
            "\n",
            r#"{"schema":1,"event":"kernel.network_device.attention","level":"info","passes":150,"rounds":6,"declined":144,"unreadable":0,"given_up_on":1,"interval":25,"waiting_now":1,"held_for_the_loop":true,"asked_again":6,"asked_times":4,"ask_again_after":25,"asks_at_most":4,"renewals_sent":0,"renewals_refused":0,"lease_seconds":86400,"renewal_moment_known":true,"frames_read":2,"frames_acted_on":2,"answers_heard":11,"sent_after_waiting":2,"held_answerable":true,"questions_outstanding":3,"gate_accepted":4,"gate_turned_away":5,"turned_away_elsewhere":1,"turned_away_protocol":0,"turned_away_port":0,"datagrams":2,"leases_reread":1,"renewal_forced":true,"gate_cases":7,"gate_as_expected":7,"case_echo_for_us":true,"case_datagram_on_our_port":true,"case_addressed_elsewhere":true,"case_protocol_unhandled":true,"case_port_unhandled":true,"case_not_a_packet":true,"case_refused_by_a_rule":true,"gate_accepted_moved":2,"gate_refused_moved":5,"policy_rules":2,"policy_default_refuses":true,"allowed_by_rule":4,"refused_by_rule":1,"refused_by_default":2}"#,
        )
        .to_string()
    }

    #[test]
    fn the_idle_transcript_is_accepted() {
        verify_idle_transcript(&good_idle()).expect("the live transcript");
    }

    #[test]
    fn an_idle_transcript_with_no_attention_is_refused() {
        // Controlled live by removing the call from the shell's loop: the run
        // then ends at the prompt with no record at all, which is how the work
        // is known to come from that loop and nowhere else.
        let silent: String = good_idle()
            .lines()
            .filter(|line| !line.contains(attention_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_idle_transcript(&silent).unwrap_err();
        assert!(
            error.contains("never reached the shell's idle loop"),
            "{error}"
        );
    }

    #[test]
    fn an_idle_loop_that_never_went_round_is_refused() {
        let still = good_idle().replace(r#""passes":150"#, r#""passes":0"#);
        let error = verify_idle_transcript(&still).unwrap_err();
        assert!(error.contains("never went round"), "{error}");
    }

    #[test]
    fn an_interval_of_zero_is_refused() {
        // Otherwise "periodic" means "on every wake", which is what the
        // interval exists to prevent.
        let always = good_idle().replace(r#""interval":25"#, r#""interval":0"#);
        let error = verify_idle_transcript(&always).unwrap_err();
        assert!(error.contains("interval decides nothing"), "{error}");
    }

    #[test]
    fn attention_that_never_ran_is_refused() {
        let never = good_idle()
            .replace(r#""rounds":6"#, r#""rounds":0"#)
            .replace(r#""declined":144"#, r#""declined":150"#);
        let error = verify_idle_transcript(&never).unwrap_err();
        assert!(error.contains("Nothing periodic happens"), "{error}");
    }

    #[test]
    fn attention_that_declined_nothing_is_refused() {
        // Controlled live by removing the interval check: rounds then equals
        // passes exactly, 250 of each.
        let eager = good_idle()
            .replace(r#""rounds":6"#, r#""rounds":150"#)
            .replace(r#""declined":144"#, r#""declined":0"#);
        let error = verify_idle_transcript(&eager).unwrap_err();
        assert!(error.contains("interval is not being applied"), "{error}");
    }

    #[test]
    fn passes_that_do_not_add_up_are_refused() {
        let lost = good_idle().replace(r#""declined":144"#, r#""declined":100"#);
        let error = verify_idle_transcript(&lost).unwrap_err();
        assert!(error.contains("went unaccounted for"), "{error}");
    }

    #[test]
    fn an_idle_sweep_with_nothing_held_for_it_is_refused() {
        let nothing = good_idle().replace(
            r#""held_for_the_loop":true"#,
            r#""held_for_the_loop":false"#,
        );
        let error = verify_idle_transcript(&nothing).unwrap_err();
        assert!(
            error.contains("cannot be told from one that does not work"),
            "{error}"
        );
    }

    #[test]
    fn a_loop_that_runs_on_time_and_sweeps_nothing_is_refused() {
        // Measured: with the probe stopped at three rounds this is exactly
        // what came back, because the third round sits on the boundary and the
        // boundary is `>`.
        let idle = good_idle().replace(r#""given_up_on":1"#, r#""given_up_on":0"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("runs on time and does no work"), "{error}");
    }

    #[test]
    fn a_periodic_sweep_that_took_the_unmeasurable_packet_is_refused() {
        // The periodic path is a second way into `expire` and has to honour
        // the same rule: nothing is dropped for an age nobody read.
        let greedy = good_idle().replace(r#""waiting_now":1"#, r#""waiting_now":0"#);
        let error = verify_idle_transcript(&greedy).unwrap_err();
        assert!(error.contains("age nobody can measure"), "{error}");
    }

    #[test]
    fn a_transcript_with_no_question_is_refused() {
        let silent: String = good()
            .lines()
            .filter(|line| !line.contains(question_event))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_transcript(&silent).unwrap_err();
        assert!(error.contains("carried no"), "{error}");
    }

    #[test]
    fn a_question_that_never_went_out_is_refused() {
        let mute = good()
            .replace(r#""asked":true"#, r#""asked":false"#)
            .replace(
                r#""why_unasked":"none""#,
                r#""why_unasked":"no_address_of_ours""#,
            );
        let error = verify_transcript(&mute).unwrap_err();
        assert!(error.contains("cannot ask who holds an address"), "{error}");
        // The reason travels with the refusal: "a question did not go out" is
        // not actionable and "no_address_of_ours" is.
        assert!(error.contains("no_address_of_ours"), "{error}");
    }

    #[test]
    fn a_question_nothing_came_back_from_is_refused() {
        let silence = good().replace(r#""frames":1"#, r#""frames":0"#);
        let error = verify_transcript(&silence).unwrap_err();
        assert!(
            error.contains("not a question anything can read"),
            "{error}"
        );
    }

    #[test]
    fn a_lease_the_server_never_named_is_refused() {
        // The option that went unread until now. Without it an address is held
        // as though it were this host's for ever.
        let wrong = good().replace(
            r#""lease_seconds":86400,"lease_named":true,"moment_is_known":false"#,
            r#""lease_seconds":0,"lease_named":false,"moment_is_known":false"#,
        );
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(error.contains("the server named no lease"), "{error}");
    }

    #[test]
    fn a_lease_that_is_named_but_zero_is_refused() {
        // A lease of no length and a lease nobody named are different things.
        let wrong = good().replace(
            r#""lease_seconds":86400,"lease_named":true,"moment_is_known":false"#,
            r#""lease_seconds":0,"lease_named":true,"moment_is_known":false"#,
        );
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(error.contains("reads as zero seconds"), "{error}");
    }

    #[test]
    fn a_renewal_that_never_went_out_is_refused() {
        // Qualified by `to_a_known_server`: `asked` appears in no other
        // record, but the refusal string does, and an unqualified edit to that
        // would land in the question record.
        let wrong = good().replace(
            r#""asked":true,"to_a_known_server":true,"refusal":"none""#,
            r#""asked":false,"to_a_known_server":true,"refusal":"no_device""#,
        );
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(error.contains("no renewal went out"), "{error}");
        assert!(error.contains("go to somebody else"), "{error}");
    }

    #[test]
    fn a_renewal_sent_to_nobody_in_particular_is_refused() {
        let wrong = good().replace(
            r#""asked":true,"to_a_known_server":true"#,
            r#""asked":true,"to_a_known_server":false"#,
        );
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(error.contains("did not go to a known server"), "{error}");
    }

    #[test]
    fn a_renewal_the_server_would_not_answer_is_refused() {
        // The one thing a run can actually show about the renewal: that the
        // message is one the server accepts.
        let wrong = good().replace(
            r#""acknowledged":true,"granted_again_for":86400"#,
            r#""acknowledged":false,"granted_again_for":0"#,
        );
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(error.contains("did not acknowledge the renewal"), "{error}");
    }

    #[test]
    fn a_renewal_acknowledged_with_no_lease_is_refused() {
        let wrong = good().replace(
            r#""acknowledged":true,"granted_again_for":86400"#,
            r#""acknowledged":true,"granted_again_for":0"#,
        );
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(error.contains("granted no lease"), "{error}");
    }

    #[test]
    fn a_renewal_the_counter_did_not_see_is_refused() {
        // The counter is what the idle loop's report is built on, so the two
        // disagreeing means the loop's own figures cannot be trusted.
        let wrong = good().replace(r#""renewals":1}"#, r#""renewals":0}"#);
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(
            error.contains("counter and the send path disagree"),
            "{error}"
        );
    }

    #[test]
    fn a_renewal_moment_called_knowable_and_zero_is_refused() {
        // Zero is a real tick. Calling it knowable AND zero would renew at
        // once and go on renewing -- the bug 0345 exists to prevent, in its
        // newest hiding place.
        let wrong = good().replace(
            r#""moment_is_known":false,"moment":0"#,
            r#""moment_is_known":true,"moment":0"#,
        );
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(error.contains("called knowable and is zero"), "{error}");
    }

    #[test]
    fn a_frame_that_was_not_an_answer_is_refused() {
        // A frame leaving is not a question. This is what a malformed one
        // looks like: something comes back, but not an answer about the
        // address asked about.
        // Qualified by its neighbour: another record carries an `answered` too,
        // and an unqualified replacement fails a different guard. The third
        // time this has happened -- two records sharing a field name is how a
        // fixture edit lands somewhere it was not aimed.
        let wrong = good().replace(
            r#""answered":true,"holder_matches_what_we_knew":true"#,
            r#""answered":false,"holder_matches_what_we_knew":true"#,
        );
        let error = verify_transcript(&wrong).unwrap_err();
        assert!(
            error.contains("A frame leaving is not a question"),
            "{error}"
        );
    }

    #[test]
    fn an_answer_naming_a_different_holder_is_refused() {
        // The two sources are the answer and what DHCP learned, which are
        // independent, so a disagreement is real evidence of a problem.
        let odd = good().replace(
            r#""holder_matches_what_we_knew":true"#,
            r#""holder_matches_what_we_knew":false"#,
        );
        let error = verify_transcript(&odd).unwrap_err();
        assert!(
            error.contains("two independent sources and they disagree"),
            "{error}"
        );
    }

    #[test]
    fn a_transcript_with_no_opening_rules_is_refused() {
        let idle = good_idle()
            .lines()
            .filter(|line| !line.contains(r#""when":"opening""#))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("not WHICH"), "{error}");
    }

    #[test]
    fn a_transcript_with_no_answered_rules_is_refused() {
        let idle = good_idle()
            .lines()
            .filter(|line| !line.contains(r#""when":"asked""#))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("nothing a reader could show"), "{error}");
    }

    #[test]
    fn a_third_opening_rule_is_refused() {
        // A policy that quietly grew is a policy nobody argued for.
        let extra = r#"{"schema":1,"event":"bootstrap_shell.firewall.rule","level":"info","when":"opening","at":2,"allows":true,"protocol":6,"to_port":22,"from":null,"from_prefix":null}"#;
        let idle = format!("{}\n{extra}", good_idle());
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("ADR 0353 argues for exactly"), "{error}");
    }

    #[test]
    fn an_opening_rule_that_widened_is_refused() {
        // The source says what this host was BUILT to open with; the run says
        // what it DID.
        let idle = good_idle().replace(
            r#""when":"opening","at":0,"allows":true,"protocol":1,"to_port":null,"from":"10.0.2.0","from_prefix":24"#,
            r#""when":"opening","at":0,"allows":true,"protocol":1,"to_port":null,"from":null,"from_prefix":null"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("this host is built"), "{error}");
    }

    #[test]
    fn an_opening_rule_that_turned_into_a_refusal_is_refused() {
        let idle = good_idle().replace(
            r#""when":"opening","at":1,"allows":true"#,
            r#""when":"opening","at":1,"allows":false"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("reported `false 17 68"), "{error}");
    }

    #[test]
    fn opening_rules_numbered_out_of_order_are_refused() {
        // First match wins, so the numbers are the policy.
        let idle = good_idle()
            .replace(r#""when":"opening","at":0"#, r#""when":"opening","at":5"#)
            .replace(r#""when":"opening","at":1"#, r#""when":"opening","at":6"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("the numbers are the policy"), "{error}");
    }

    #[test]
    fn an_answer_that_differs_from_the_opening_policy_is_refused() {
        // The surface adds a rule and takes it off again, so by the end the
        // two agree. One that does not means something was left behind.
        let idle = good_idle().replace(
            r#""when":"asked","at":1,"allows":true,"protocol":17,"to_port":68"#,
            r#""when":"asked","at":1,"allows":true,"protocol":17,"to_port":7"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("leave the policy as it found it"), "{error}");
    }

    #[test]
    fn a_null_protocol_is_not_read_as_protocol_zero() {
        // A reader that turned null into 0 would read "any protocol" as
        // "protocol 0", which is a real protocol, and the rule would look
        // narrower than it is.
        let idle = good_idle().replace(
            r#""when":"opening","at":0,"allows":true,"protocol":1"#,
            r#""when":"opening","at":0,"allows":true,"protocol":0"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("reported `true 0 null"), "{error}");
    }

    #[test]
    fn a_transcript_with_no_surface_record_is_refused() {
        let idle = good_idle()
            .lines()
            .filter(|line| !line.contains("firewall.surface"))
            .collect::<Vec<_>>()
            .join("\n");
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("nothing typed at"), "{error}");
    }

    #[test]
    fn a_rule_that_never_reached_the_policy_is_refused() {
        let idle = good_idle().replace(r#""added":true"#, r#""added":false"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("did not reach the policy"), "{error}");
    }

    #[test]
    fn a_rule_that_is_not_the_rule_typed_is_refused() {
        // The control that mattered: a clause dropped between the words and
        // the rule leaves `added` true, so counting the rules passes.
        let idle = good_idle().replace(r#""as_typed":true"#, r#""as_typed":false"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("not the rule that was typed"), "{error}");
    }

    #[test]
    fn an_unreadable_line_that_changed_the_policy_is_refused() {
        let idle = good_idle().replace(
            r#""unread_changed_nothing":true"#,
            r#""unread_changed_nothing":false"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("half-applied"), "{error}");
    }

    #[test]
    fn a_rule_that_cannot_be_taken_back_off_is_refused() {
        let idle = good_idle().replace(r#""forgotten":true"#, r#""forgotten":false"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("taken back off"), "{error}");
    }

    #[test]
    fn a_default_that_cannot_be_set_both_ways_is_refused() {
        for field in ["default_opened", "default_closed_again"] {
            let idle = good_idle().replace(
                &format!(r#""{field}":true"#),
                &format!(r#""{field}":false"#),
            );
            let error = verify_idle_transcript(&idle).unwrap_err();
            assert!(error.contains("both ways"), "{field}: {error}");
        }
    }

    #[test]
    fn a_surface_that_left_the_policy_wider_is_refused() {
        // A probe that widens the live policy and leaves it widened is a hole
        // opened by the thing meant to check there was not one.
        let idle = good_idle().replace(r#""as_found":true"#, r#""as_found":false"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("as it found it"), "{error}");
    }

    #[test]
    fn two_surface_records_are_refused() {
        let surface = good_idle()
            .lines()
            .find(|line| line.contains("firewall.surface"))
            .expect("the surface record")
            .to_string();
        let idle = format!("{}\n{surface}", good_idle());
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("more than once"), "{error}");
    }

    #[test]
    fn a_policy_with_no_rules_is_refused() {
        // An empty policy refuses everything: the right default and the wrong
        // behaviour. With no rules this host answers nothing and cannot keep
        // its own address.
        let idle = good_idle().replace(r#""policy_rules":2"#, r#""policy_rules":0"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("no rule is in force"), "{error}");
    }

    #[test]
    fn a_policy_that_allows_by_default_is_refused() {
        // A packet accepted because no rule objected, rather than because a
        // rule wanted it, is the opposite of what a filter is for.
        let idle = good_idle().replace(
            r#""policy_default_refuses":true"#,
            r#""policy_default_refuses":false"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("default is to allow"), "{error}");
    }

    #[test]
    fn a_policy_whose_rules_never_allow_anything_is_refused() {
        let idle = good_idle().replace(r#""allowed_by_rule":4"#, r#""allowed_by_rule":0"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("allowed by a rule"), "{error}");
    }

    #[test]
    fn a_policy_whose_rules_only_ever_allow_is_refused() {
        // Indistinguishable from no rules at all behind a refusing default --
        // which is exactly what the opening policy was until a case was added
        // that installs a refusing rule.
        let idle = good_idle().replace(r#""refused_by_rule":1"#, r#""refused_by_rule":0"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("no rule ever refused anything"), "{error}");
    }

    #[test]
    fn a_rule_that_did_not_refuse_what_it_names_is_refused() {
        let idle = good_idle().replace(
            r#""case_refused_by_a_rule":true"#,
            r#""case_refused_by_a_rule":false"#,
        );
        let idle = idle.replace(r#""gate_as_expected":7"#, r#""gate_as_expected":6"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("did not refuse it"), "{error}");
    }

    #[test]
    fn a_battery_that_offered_nothing_is_refused() {
        // Without the battery every refusal the gate can reach is exercised by
        // unit tests and by nothing a run can see -- 0351 measured a gate that
        // always said yes and got an IDENTICAL run.
        let idle = good_idle().replace(
            r#""gate_cases":7,"gate_as_expected":7"#,
            r#""gate_cases":0,"gate_as_expected":0"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(
            error.contains("no case was put in front of the gate"),
            "{error}"
        );
    }

    #[test]
    fn a_packet_addressed_elsewhere_that_got_through_is_refused() {
        // Exactly what the always-yes control produces, named.
        let idle = good_idle().replace(
            r#""case_addressed_elsewhere":true"#,
            r#""case_addressed_elsewhere":false"#,
        );
        let idle = idle.replace(r#""gate_as_expected":7"#, r#""gate_as_expected":6"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(
            error.contains("addressed to another host was not refused"),
            "{error}"
        );
    }

    #[test]
    fn a_datagram_on_our_own_port_that_was_turned_away_is_refused() {
        let idle = good_idle().replace(
            r#""case_datagram_on_our_port":true"#,
            r#""case_datagram_on_our_port":false"#,
        );
        let idle = idle.replace(r#""gate_as_expected":7"#, r#""gate_as_expected":6"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(
            error.contains("the port this host answers was not allowed"),
            "{error}"
        );
    }

    #[test]
    fn a_tally_disagreeing_with_the_cases_is_refused() {
        // Every case true and the tally short: one of the two is lying and
        // there is no way to tell which.
        let idle = good_idle().replace(r#""gate_as_expected":7"#, r#""gate_as_expected":6"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(
            error.contains("The tally and the cases disagree"),
            "{error}"
        );
    }

    #[test]
    fn a_battery_whose_frames_never_reached_the_gate_is_refused() {
        // A battery that built no frame at all would pass every case by never
        // testing one. The gate's own counters are what catch that.
        let idle = good_idle().replace(
            r#""gate_accepted_moved":2,"gate_refused_moved":5"#,
            r#""gate_accepted_moved":0,"gate_refused_moved":0"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("cannot have been"), "{error}");
        assert!(error.contains("by never testing one"), "{error}");
    }

    #[test]
    fn a_gate_that_lets_nothing_through_is_refused() {
        let shut = good_idle().replace(
            r#""gate_accepted":4,"gate_turned_away":5"#,
            r#""gate_accepted":0,"gate_turned_away":9"#,
        );
        let error = verify_idle_transcript(&shut).unwrap_err();
        assert!(error.contains("the gate let nothing through"), "{error}");
    }

    #[test]
    fn refusals_adding_up_to_more_than_the_total_are_refused() {
        let wrong = good_idle().replace(
            r#""gate_turned_away":5,"turned_away_elsewhere":1"#,
            r#""gate_turned_away":1,"turned_away_elsewhere":9"#,
        );
        let error = verify_idle_transcript(&wrong).unwrap_err();
        assert!(error.contains("the total disagree"), "{error}");
    }

    #[test]
    fn a_datagram_never_delivered_is_refused() {
        // What this host did before the gate: read a UDP arrival, count it and
        // drop it, which is what left a renewal unheard.
        let idle = good_idle().replace(r#""datagrams":2"#, r#""datagrams":0"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("no datagram was delivered"), "{error}");
    }

    #[test]
    fn a_lease_never_reread_from_the_wire_is_refused() {
        let idle = good_idle().replace(r#""leases_reread":1"#, r#""leases_reread":0"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("no lease was re-recorded"), "{error}");
    }

    #[test]
    fn a_loop_that_reads_nothing_is_refused() {
        // What this host did after boot until now: nothing listening, so a
        // question put to it goes unanswered and it cannot be reached.
        let deaf = good_idle().replace(
            r#""frames_read":2,"frames_acted_on":2"#,
            r#""frames_read":0,"frames_acted_on":0"#,
        );
        let error = verify_idle_transcript(&deaf).unwrap_err();
        assert!(error.contains("took no frame off the wire"), "{error}");
        assert!(error.contains("cannot be reached"), "{error}");
    }

    #[test]
    fn frames_read_and_never_acted_on_are_refused() {
        let idle = good_idle().replace(
            r#""frames_read":2,"frames_acted_on":2"#,
            r#""frames_read":4,"frames_acted_on":0"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("no handler acted on any of"), "{error}");
    }

    #[test]
    fn more_frames_handled_than_arrived_is_refused() {
        let idle = good_idle().replace(
            r#""frames_read":2,"frames_acted_on":2"#,
            r#""frames_read":1,"frames_acted_on":2"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("More handled than arrived"), "{error}");
    }

    #[test]
    fn a_held_packet_that_never_went_out_is_refused() {
        // Hearing an answer is only worth doing if the packet held for it then
        // goes out.
        let idle = good_idle().replace(r#""sent_after_waiting":2"#, r#""sent_after_waiting":0"#);
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(error.contains("sent after waiting"), "{error}");
    }

    #[test]
    fn a_single_question_slot_is_refused() {
        // Reverses what was pinned as a stated limitation. One slot meant an
        // answer about any address cancelled the retry of every other.
        let idle = good_idle().replace(
            r#""questions_outstanding":3"#,
            r#""questions_outstanding":1"#,
        );
        let error = verify_idle_transcript(&idle).unwrap_err();
        assert!(
            error.contains("cancels the retry of every other"),
            "{error}"
        );
    }

    #[test]
    fn a_question_never_asked_again_is_refused() {
        // Controlled live by removing the retry from attention: an unanswered
        // question is then asked once and the packet behind it waits out its
        // welcome in silence, which is the behaviour this exists to end.
        let once = good_idle().replace(r#""asked_again":6"#, r#""asked_again":0"#);
        let error = verify_idle_transcript(&once).unwrap_err();
        assert!(
            error.contains("waits out its welcome in silence"),
            "{error}"
        );
    }

    #[test]
    fn a_retry_rate_finer_than_the_interval_is_refused() {
        // Attention can only act when it runs, so the interval is a ceiling on
        // how often anything is retried. A smaller number here is a fiction --
        // and it was a real one: the interval was half the span and claimed a
        // quarter-span retry.
        let fiction = good_idle().replace(r#""ask_again_after":25"#, r#""ask_again_after":10"#);
        let error = verify_idle_transcript(&fiction).unwrap_err();
        assert!(error.contains("the smaller number is a fiction"), "{error}");
    }

    #[test]
    fn a_retry_budget_of_zero_is_refused() {
        for (field, value) in [
            (r#""ask_again_after":25"#, r#""ask_again_after":0"#),
            (r#""asks_at_most":4"#, r#""asks_at_most":0"#),
        ] {
            let none = good_idle().replace(field, value);
            let error = verify_idle_transcript(&none).unwrap_err();
            assert!(error.contains("nothing is retried"), "{field}: {error}");
        }
    }

    #[test]
    fn asking_past_the_cap_is_refused() {
        // Otherwise this host keeps asking about an address nobody holds, for
        // a packet that is given up on regardless.
        let forever = good_idle().replace(r#""asked_times":4"#, r#""asked_times":9"#);
        let error = verify_idle_transcript(&forever).unwrap_err();
        assert!(
            error.contains("keep asking about an address nobody holds"),
            "{error}"
        );
    }
}
