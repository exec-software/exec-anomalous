#[path = "line_editor.rs"]
mod editing;
mod language;

use crate::console::{screen_console, serial_port};
use crate::input::{key_event, ps2_keyboard};
use anomalous_abi::{abi_major, abi_minor};
use core::fmt::Write;
use editing::{line_capacity, line_editor};
use language::{builtin_kind, classify, parse};

const shell_version: &str = "0.1.0";

/// Run the intentionally narrow, ring-0 bootstrap command environment.
///
/// This loop exists only to bring up input, rendering, parsing, and observable
/// command dispatch. It is not the future user-space shell or a security
/// boundary, and every milestone-zero built-in is a local display operation.
pub fn run(mut screen: screen_console, serial: &mut serial_port) -> ! {
    let mut keyboard = ps2_keyboard::new();
    let mut editor = line_editor::new();
    let mut sequence = 0u64;
    let mut capacity_reported = false;

    screen.initialize();
    let _ = writeln!(screen, "Anomalous bootstrap shell {shell_version}");
    let _ = writeln!(screen, "Type help for available commands.\n");
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"bootstrap_shell.ready","level":"info","input":"ps2_set_1","line_capacity":{line_capacity}}}"#
    );
    write_prompt(&mut screen, serial, sequence);

    loop {
        let Some(event) = keyboard.poll() else {
            core::hint::spin_loop();
            continue;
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
                    sequence = sequence.wrapping_add(1);
                    dispatch(line.command, line.arguments, sequence, &mut screen, serial);
                }
                editor.clear();
                capacity_reported = false;
                write_prompt(&mut screen, serial, sequence);
            }
        }
    }
}

fn write_prompt(screen: &mut screen_console, serial: &mut serial_port, sequence: u64) {
    let _ = write!(screen, "anomalous> ");
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"bootstrap_shell.prompt","level":"debug","after_sequence":{sequence}}}"#
    );
}

fn dispatch(
    command: &str,
    arguments: &str,
    sequence: u64,
    screen: &mut screen_console,
    serial: &mut serial_port,
) {
    let kind = classify(command);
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
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"bootstrap_shell.result","level":"info","sequence":{sequence},"kind":"help","commands":["help","version","about","clear","echo"]}}"#
            );
            "ok"
        }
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
}
