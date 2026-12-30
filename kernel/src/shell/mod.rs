#[path = "line_editor.rs"]
mod editing;
#[cfg(not(feature = "virtio_network_probe"))]
mod firewall_words;

/// `firewall` in the help record, in the builds that have it. One copy of each
/// command list rather than four, so a build's list cannot drift from what it
/// answers.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
const firewall_in_help: &str = r#","firewall""#;
#[cfg(any(test, feature = "virtio_network_probe"))]
const firewall_in_help: &str = "";
mod language;

use crate::console::{screen_console, serial_port};
use crate::input::{bootstrap_input_decoder, bootstrap_input_delivery, key_event};
use anomalous_abi::{abi_major, abi_minor};
use core::fmt::Write;
use editing::{line_capacity, line_editor};
use language::{builtin_kind, classify_for_session, parse};

const shell_version: &str = "0.1.0";

/// Run the intentionally narrow, ring-0 bootstrap command environment.
///
/// This loop exists only to bring up input, rendering, parsing, and observable
/// command dispatch. It is not the future user-space shell or a security
/// boundary, and every milestone-zero built-in is a local display operation.
pub fn run(screen: screen_console, serial: &mut serial_port, input_available: bool) -> ! {
    let mut input = bootstrap_input_decoder::new();
    run_session(screen, serial, input_available, &mut input, false);
    crate::arch::halt_forever()
}

/// Borrow the launcher's decoder so held modifiers and input-loss state have
/// one continuous lifetime across the temporary shell surface.
#[cfg(feature = "desktop_dev")]
pub fn run_desktop_session(
    screen: screen_console,
    serial: &mut serial_port,
    input: &mut bootstrap_input_decoder,
) {
    run_session(screen, serial, true, input, true);
}

/// Start a fresh bootstrap input adapter after the native service has retired.
/// Returning consumes the console owner before the next native presenter starts.
#[cfg(feature = "workspace_dev")]
pub fn run_workspace_session(
    screen: screen_console,
    serial: &mut serial_port,
    input_available: bool,
) {
    let mut input = bootstrap_input_decoder::new();
    run_session(screen, serial, input_available, &mut input, input_available);
}

fn run_session(
    mut screen: screen_console,
    serial: &mut serial_port,
    input_available: bool,
    input: &mut bootstrap_input_decoder,
    return_to_desktop: bool,
) {
    let mut editor = line_editor::new();
    let mut sequence = 0u64;
    let mut capacity_reported = false;

    screen.initialize();
    let _ = writeln!(screen, "Anomalous bootstrap shell {shell_version}");
    if input_available {
        let _ = writeln!(screen, "Input: interrupt-driven physical keyboard");
    } else {
        let _ = writeln!(screen, "Input unavailable; timer diagnostics remain active");
    }
    let _ = writeln!(screen, "Type help for available commands.\n");
    #[cfg(any(feature = "desktop_dev", feature = "workspace_dev"))]
    if return_to_desktop {
        let _ = writeln!(screen, "Type desktop to open the desktop.\n");
    }
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"bootstrap_shell.ready","level":"info","input":"interrupt_ps2_set_1","input_available":{input_available},"input_source_generation":{},"input_queue_capacity":{},"line_capacity":{line_capacity}}}"#,
        crate::input::ps2_source_generation,
        crate::input::ps2_queue_capacity
    );
    write_prompt(&mut screen, serial, sequence);

    #[cfg(feature = "network_idle_probe")]
    #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
    let mut passes: u32 = 0;
    // Leave the idle loop something with a measurable age to find, so that a
    // sweep which runs on time and sweeps nothing cannot pass for one that
    // works.
    #[cfg(feature = "network_idle_probe")]
    #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
    // The answerable one FIRST, and the order is load-bearing. Only one
    // question is outstanding at a time (0342's limit, which 0348 named and
    // did not widen), so whichever packet is held last owns the slot. Held the
    // other way round, the answer to this one clears the slot and the retry
    // has nothing left to re-ask -- `asked_again` measured 0 and the retry
    // demonstration vanished, which is how this was found.
    #[cfg(feature = "network_idle_probe")]
    #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
    let held_answerable = crate::arch::hold_one_that_can_be_answered();
    #[cfg(feature = "network_idle_probe")]
    #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
    let held_for_the_loop = crate::arch::hold_one_for_the_idle_loop();
    // And send one renewal now, so an acknowledgement arrives while the loop
    // is running. The real moment is a day away.
    #[cfg(feature = "network_idle_probe")]
    #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
    let renewal_forced = crate::arch::force_one_renewal();
    // And put every verdict the gate can reach in front of it. On this segment
    // nothing refusable ever arrives on its own, so without this the refusal
    // paths are exercised by unit tests and by nothing a run can see.
    #[cfg(feature = "network_idle_probe")]
    #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
    let gate = crate::arch::test_the_gate();
    // And type at the firewall, through `dispatch`, the way a person would.
    //
    // The grammar has its own tests and the policy has its own tests; neither
    // shows that the WORD reaches them. `classify` has to return the verb, the
    // match arm has to be there, and the arch functions have to be exported --
    // three joins, every one of which compiles clean while doing nothing.
    #[cfg(feature = "network_idle_probe")]
    #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
    let _ = the_firewall_surface(&mut screen, serial);

    loop {
        // One pass of the network's periodic attention, before looking for
        // input. This is the kernel's only steady state: the interrupt handler
        // cannot do work that takes a borrow (ADR 0339), and nothing else runs
        // again later. Usually it declines -- the cost of a pass is one clock
        // reading -- so it is taken before the wait rather than after, and the
        // loop's behaviour for a keystroke is unchanged.
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        let _ = crate::arch::attend_to_the_network();

        let delivery = crate::arch::with_external_interrupts_disabled(|| {
            // SAFETY: The architecture critical section holds IF clear on the
            // BSP while NMI remains masked and no other CPU exists.
            unsafe { crate::input::poll_physical_input_if_disabled() }
        });
        let Some(delivery) = delivery else {
            input_failure(&mut screen, serial, "critical_section_unavailable");
        };
        let Some(delivery) = delivery else {
            let waited = crate::arch::wait_for_interrupt_if_idle(|| {
                // SAFETY: The architecture invokes this predicate with IF
                // clear under the same single-BSP exclusion contract.
                unsafe { crate::input::ps2_delivery_ready_if_disabled() }
            });
            if !waited {
                input_failure(&mut screen, serial, "interrupt_wait_unavailable");
            }
            // The idle probe watches this loop for a bounded stretch and then
            // stops the machine, so that what periodic attention does here can
            // be read off a transcript. Nothing else about the loop changes:
            // this is the loop the shipped image runs.
            #[cfg(feature = "network_idle_probe")]
            #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
            {
                passes += 1;
                if crate::arch::idle_probe_is_over(passes) {
                    crate::arch::report_what_attention_has_done(
                        serial,
                        passes,
                        held_for_the_loop,
                        held_answerable,
                        renewal_forced,
                        &gate,
                    );
                    crate::arch::qemu_exit_success();
                    crate::arch::halt_forever();
                }
            }
            continue;
        };
        let Some(delivery) = input.consume(delivery) else {
            continue;
        };
        let event = match delivery {
            bootstrap_input_delivery::key(record) => record.into_payload(),
            bootstrap_input_delivery::loss(loss) => {
                editor.clear();
                capacity_reported = false;
                if loss.terminal_reason().is_some() {
                    input_failure(&mut screen, serial, "source_identity_exhausted");
                }
                let first_sequence = loss
                    .first_sequence()
                    .unwrap_or_else(|| input_failure(&mut screen, serial, "loss_identity_missing"))
                    .get();
                let last_sequence = loss
                    .last_sequence()
                    .unwrap_or_else(|| input_failure(&mut screen, serial, "loss_identity_missing"))
                    .get();
                let rearmed_generation = crate::arch::with_external_interrupts_disabled(|| {
                    crate::arch::rearm_keyboard_input_after_loss()
                })
                .flatten();
                let rearmed = rearmed_generation.is_some();
                let _ = writeln!(screen);
                let _ = writeln!(
                    screen,
                    "Keyboard delivery was interrupted; unfinished input was discarded."
                );
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"bootstrap_shell.input.loss","level":"warn","source_generation":{},"first_sequence":{first_sequence},"last_sequence":{last_sequence},"lost_count":{},"rearmed":{rearmed},"new_source_generation":{}}}"#,
                    loss.source().generation(),
                    loss.lost_count(),
                    rearmed_generation.unwrap_or(0)
                );
                if !rearmed {
                    input_failure(&mut screen, serial, "source_rearm_failed");
                }
                write_prompt(&mut screen, serial, sequence);
                continue;
            }
        };
        match event {
            key_event::character(byte) => {
                if editor.push(byte) {
                    screen.write_input(byte);
                } else if !capacity_reported {
                    let _ = writeln!(screen);
                    let _ = writeln!(screen, "Input limit reached: {line_capacity} bytes.");
                    let _ = write!(screen, "anomalous> {}", editor.as_str());
                    let _ = writeln!(
                        serial,
                        r#"{{"schema":1,"event":"bootstrap_shell.input.rejected","level":"warn","reason":"line_capacity"}}"#
                    );
                    capacity_reported = true;
                }
            }
            key_event::backspace => {
                if editor.backspace() {
                    screen.backspace();
                }
            }
            key_event::enter => {
                let _ = writeln!(screen);
                if let Some(line) = parse(editor.as_str()) {
                    sequence = sequence.checked_add(1).unwrap_or_else(|| {
                        input_failure(&mut screen, serial, "sequence_exhausted")
                    });
                    if dispatch(
                        line.command,
                        line.arguments,
                        sequence,
                        &mut screen,
                        serial,
                        return_to_desktop,
                    ) {
                        editor.clear();
                        return;
                    }
                }
                editor.clear();
                capacity_reported = false;
                write_prompt(&mut screen, serial, sequence);
            }
        }
    }
}

fn input_failure(screen: &mut screen_console, serial: &mut serial_port, reason: &str) -> ! {
    let _ = writeln!(screen);
    let _ = writeln!(screen, "Input path halted. See serial diagnostics.");
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"bootstrap_shell.input.failed","level":"fatal","reason":"{reason}"}}"#
    );
    crate::arch::disable_external_interrupts();
    crate::arch::qemu_exit_failure();
    crate::arch::halt_forever()
}

fn write_prompt(screen: &mut screen_console, serial: &mut serial_port, sequence: u64) {
    let _ = write!(screen, "anomalous> ");
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"bootstrap_shell.prompt","level":"debug","after_sequence":{sequence}}}"#
    );
}

/// Each rule, as data.
///
/// # Why one record per rule
///
/// Printing them to the screen told a person and nobody else. Anything that
/// wants to *show* this -- a settings pane, a reader of a run -- needs the
/// rules themselves, and a count is not the rules.
///
/// One flat record each rather than one record carrying a list, because the
/// reader on the other end takes scalars and refuses an array outright. That
/// is a limit worth keeping: a rule per line stays greppable, and a run with
/// four rules reads as four lines rather than one long one.
///
/// `when` says which moment a rule was read at -- `opening` for the policy the
/// boot path set, `asked` for an answer to somebody typing `show`. Without it
/// two readings are indistinguishable, and a reader cannot tell the policy in
/// force from the one this host started with.
///
/// **`null` is any.** Not a zero and not an absent field: there is no spare
/// value in a protocol or port, so a zero standing for any would be a rule
/// about whatever number got picked, and an absent field cannot be told from
/// one a writer forgot.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub(crate) fn report_the_rules(
    serial: &mut serial_port,
    when: &str,
    rules: &[crate::arch::firewall_rule],
) {
    for (at, rule) in rules.iter().enumerate() {
        let _ = write!(
            serial,
            r#"{{"schema":1,"event":"bootstrap_shell.firewall.rule","level":"info","when":"{when}","at":{at},"allows":{},"#,
            rule.allows
        );
        match rule.protocol {
            Some(protocol) => {
                let _ = write!(serial, r#""protocol":{protocol},"#);
            }
            None => {
                let _ = write!(serial, r#""protocol":null,"#);
            }
        }
        match rule.to_port {
            Some(port) => {
                let _ = write!(serial, r#""to_port":{port},"#);
            }
            None => {
                let _ = write!(serial, r#""to_port":null,"#);
            }
        }
        match rule.from {
            Some((address, mask)) => {
                let _ = writeln!(
                    serial,
                    r#""from":"{}.{}.{}.{}","from_prefix":{}}}"#,
                    address[0],
                    address[1],
                    address[2],
                    address[3],
                    u32::from_be_bytes(mask).count_ones()
                );
            }
            None => {
                let _ = writeln!(serial, r#""from":null,"from_prefix":null}}"#);
            }
        }
    }
}

/// `firewall` -- show or change what this host accepts off the wire.
///
/// # What this does not do
///
/// Nothing here survives a restart. The rules go back to what the boot path
/// sets every time, so this is a surface for **trying** a policy, not for
/// keeping one. A rule somebody relies on belongs in the boot path until there
/// is somewhere to write one down.
///
/// Every outcome is also written to the serial log, including the refusals,
/// because a policy change nobody can see afterwards is how a host ends up
/// with rules nobody remembers setting.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn the_firewall_command(
    screen: &mut screen_console,
    serial: &mut serial_port,
    sequence: u64,
    arguments: &str,
) -> &'static str {
    use firewall_words::{asked, read, unread_named};

    let wanted = match read(arguments) {
        Ok(wanted) => wanted,
        Err(why) => {
            let _ = writeln!(screen, "firewall: {} -- try: firewall", unread_named(why));
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.firewall","level":"warn","sequence":{sequence},"did":"refused","why":"{}"}}"#,
                unread_named(why)
            );
            return "unreadable";
        }
    };

    match wanted {
        asked::show => {
            let mut held = [crate::arch::firewall_rule {
                allows: false,
                protocol: None,
                to_port: None,
                from: None,
            }; crate::arch::firewall_room()];
            let counted = crate::arch::firewall_rules(&mut held);
            let refuses = crate::arch::firewall_default_refuses();
            for (at, rule) in held.iter().take(counted).enumerate() {
                let _ = write!(
                    screen,
                    "{at}  {}",
                    if rule.allows { "allow " } else { "refuse" }
                );
                match rule.protocol {
                    Some(1) => {
                        let _ = write!(screen, " icmp");
                    }
                    Some(6) => {
                        let _ = write!(screen, " tcp");
                    }
                    Some(17) => {
                        let _ = write!(screen, " udp");
                    }
                    // A protocol with no name here is still shown by number.
                    // Hiding it would make the rule look wider than it is.
                    Some(other) => {
                        let _ = write!(screen, " protocol {other}");
                    }
                    None => {}
                }
                if let Some(port) = rule.to_port {
                    let _ = write!(screen, " port {port}");
                }
                if let Some((address, mask)) = rule.from {
                    let _ = write!(
                        screen,
                        " from {}.{}.{}.{}/{}",
                        address[0],
                        address[1],
                        address[2],
                        address[3],
                        u32::from_be_bytes(mask).count_ones()
                    );
                }
                if rule.protocol.is_none() && rule.to_port.is_none() && rule.from.is_none() {
                    let _ = write!(screen, " anything");
                }
                let _ = writeln!(screen);
            }
            let _ = writeln!(
                screen,
                "    otherwise {}  ({counted} of {} rules)",
                if refuses { "refuse" } else { "allow" },
                crate::arch::firewall_room()
            );
            report_the_rules(serial, "asked", &held[..counted]);
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.firewall","level":"info","sequence":{sequence},"did":"show","rules":{counted},"room":{},"default_refuses":{refuses}}}"#,
                crate::arch::firewall_room()
            );
            "ok"
        }
        asked::add { allows, matching } => {
            let added = crate::arch::firewall_add(
                allows,
                matching.protocol,
                matching.to_port,
                matching.from,
            );
            if added {
                let _ = writeln!(screen, "firewall: rule added");
            } else {
                // Full, or the policy is held. Said plainly either way: a rule
                // somebody believes is in force and is not is the worst
                // outcome this command has.
                let _ = writeln!(
                    screen,
                    "firewall: NOT added -- no room, or the policy is in use"
                );
            }
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.firewall","level":"info","sequence":{sequence},"did":"add","allows":{allows},"added":{added}}}"#
            );
            if added { "ok" } else { "refused" }
        }
        asked::set_default { refuses } => {
            let set = crate::arch::firewall_set_default(refuses);
            if set && !refuses {
                // Worth saying out loud. It does not open a protocol nothing
                // handles -- capability is a separate check -- but it does
                // mean a packet is accepted because no rule objected.
                let _ = writeln!(
                    screen,
                    "firewall: default is now ALLOW -- what no rule matches is accepted"
                );
            } else if set {
                let _ = writeln!(screen, "firewall: default is now refuse");
            } else {
                let _ = writeln!(screen, "firewall: NOT set -- the policy is in use");
            }
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.firewall","level":"info","sequence":{sequence},"did":"default","refuses":{refuses},"set":{set}}}"#
            );
            if set { "ok" } else { "refused" }
        }
        asked::forget => {
            let dropped = crate::arch::firewall_forget_last();
            let _ = writeln!(
                screen,
                "{}",
                if dropped {
                    "firewall: last rule taken off"
                } else {
                    "firewall: nothing to take off"
                }
            );
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.firewall","level":"info","sequence":{sequence},"did":"forget","dropped":{dropped}}}"#
            );
            "ok"
        }
    }
}

/// Type at the firewall the way a person would, and report what happened.
///
/// Goes through `dispatch`, not through `the_firewall_command`, because the
/// thing under test is whether the WORD gets there.
///
/// Leaves the policy as it found it: every rule this adds, it takes back off.
/// A probe that widened the live policy and left it widened would be a hole
/// opened by the thing meant to check there was not one.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn the_firewall_surface(screen: &mut screen_console, serial: &mut serial_port) -> bool {
    let mut held = [crate::arch::firewall_rule {
        allows: false,
        protocol: None,
        to_port: None,
        from: None,
    }; crate::arch::firewall_room()];
    let before = crate::arch::firewall_rules(&mut held);

    // Reached at all: an unknown verb returns `false` from dispatch's own
    // reckoning, so a reachable one has to be told apart from a refused one by
    // what it DOES, not by what dispatch returns.
    let _ = dispatch("firewall", "", 9001, screen, serial, false);
    let _ = dispatch("firewall", "allow tcp port 7", 9002, screen, serial, false);
    let after_adding = crate::arch::firewall_rules(&mut held);
    let added = after_adding == before + 1;
    // The rule that arrived is the rule that was typed, not a default-shaped
    // one that happens to count the same.
    let typed_through = held[after_adding.saturating_sub(1)];
    let as_typed = typed_through.allows
        && typed_through.protocol == Some(6)
        && typed_through.to_port == Some(7)
        && typed_through.from.is_none();

    let _ = dispatch("firewall", "allow sctp", 9003, screen, serial, false);
    let unread_changed_nothing = crate::arch::firewall_rules(&mut held) == after_adding;

    let _ = dispatch("firewall", "forget", 9004, screen, serial, false);
    let forgotten = crate::arch::firewall_rules(&mut held) == before;

    let _ = dispatch("firewall", "default allow", 9005, screen, serial, false);
    let opened = !crate::arch::firewall_default_refuses();
    let _ = dispatch("firewall", "default refuse", 9006, screen, serial, false);
    let closed_again = crate::arch::firewall_default_refuses();

    let every_one =
        added && as_typed && unread_changed_nothing && forgotten && opened && closed_again;
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"bootstrap_shell.firewall.surface","level":"info","rules_before":{before},"added":{added},"as_typed":{as_typed},"unread_changed_nothing":{unread_changed_nothing},"forgotten":{forgotten},"default_opened":{opened},"default_closed_again":{closed_again},"as_found":{},"every_one":{every_one}}}"#,
        crate::arch::firewall_rules(&mut held) == before && closed_again
    );
    every_one
}

fn dispatch(
    command: &str,
    arguments: &str,
    sequence: u64,
    screen: &mut screen_console,
    serial: &mut serial_port,
    return_to_desktop: bool,
) -> bool {
    let kind = classify_for_session(command, return_to_desktop);
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"bootstrap_shell.command.received","level":"info","sequence":{sequence},"kind":"{}"}}"#,
        kind.name()
    );

    let status = match kind {
        builtin_kind::help => {
            let _ = writeln!(screen, "help       list bootstrap commands");
            let _ = writeln!(screen, "version    show kernel and control ABI versions");
            let _ = writeln!(screen, "about      describe this environment");
            let _ = writeln!(screen, "clear      clear the display");
            let _ = writeln!(screen, "echo TEXT  display literal text");
            #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
            let _ = writeln!(screen, "firewall   show or change what this host accepts");
            #[cfg(any(feature = "desktop_dev", feature = "workspace_dev"))]
            if return_to_desktop {
                let _ = writeln!(screen, "desktop    open the development desktop");
            }
            #[cfg(any(feature = "desktop_dev", feature = "workspace_dev"))]
            if return_to_desktop {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"bootstrap_shell.result","level":"info","sequence":{sequence},"kind":"help","commands":["help","version","about","clear","echo"{firewall_in_help},"desktop"]}}"#
                );
            }
            if !return_to_desktop {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"bootstrap_shell.result","level":"info","sequence":{sequence},"kind":"help","commands":["help","version","about","clear","echo"{firewall_in_help}]}}"#
                );
            }
            "ok"
        }
        #[cfg(all(not(test), not(feature = "virtio_network_probe")))]
        builtin_kind::firewall => the_firewall_command(screen, serial, sequence, arguments),
        builtin_kind::version => {
            let _ = writeln!(
                screen,
                "Anomalous kernel 0.1.0 | control ABI {abi_major}.{abi_minor}"
            );
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.result","level":"info","sequence":{sequence},"kind":"version","kernel":"{shell_version}","control_abi":"{abi_major}.{abi_minor}"}}"#
            );
            "ok"
        }
        builtin_kind::about => {
            let _ = writeln!(
                screen,
                "Anomalous is an operating system for people and machines."
            );
            let _ = writeln!(
                screen,
                "This bootstrap shell has no persistence or authority model."
            );
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.result","level":"info","sequence":{sequence},"kind":"about","environment":"kernel_bootstrap","persistent":false,"authority_model":false}}"#
            );
            "ok"
        }
        builtin_kind::clear => {
            screen.clear();
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.result","level":"info","sequence":{sequence},"kind":"clear","display_cleared":true}}"#
            );
            "ok"
        }
        builtin_kind::echo => {
            let _ = writeln!(screen, "{arguments}");
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.result","level":"info","sequence":{sequence},"kind":"echo","displayed":true,"content":"redacted"}}"#
            );
            "ok"
        }
        #[cfg(any(feature = "desktop_dev", feature = "workspace_dev"))]
        builtin_kind::desktop => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.result","level":"info","sequence":{sequence},"kind":"desktop","returned":true}}"#
            );
            "ok"
        }
        builtin_kind::unknown => {
            let _ = writeln!(screen, "Unknown command. Type help.");
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.result","level":"warn","sequence":{sequence},"kind":"unknown","reason":"unknown_command"}}"#
            );
            "unknown_command"
        }
    };

    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"bootstrap_shell.command.completed","level":"info","sequence":{sequence},"kind":"{}","status":"{status}"}}"#,
        kind.name()
    );
    #[cfg(any(feature = "desktop_dev", feature = "workspace_dev"))]
    if kind == builtin_kind::desktop {
        return true;
    }
    false
}
