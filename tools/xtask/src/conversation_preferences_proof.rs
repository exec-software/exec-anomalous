//! Compare the host and standalone conversations:load query. The parent
//! alone reads the independent Linux responses.
use super::*;
use anomalous_program_executor::{
    error as execution_error,
    flow::{self, execution_workspace, limits},
    service_error,
};
use anomalous_program_flow::{
    admitted_program, authority, error as admission_error, preference_kind,
    preference_response::{appearance, conversation, desktop, sidebar},
    validation_workspace,
};
use native_setup_state_smoke::pinned_input;
use preference_proof::{case, check_console_only, ensure, expected, probe, run_proof};

pub(super) mod fixtures;
use fixtures::{cases, edition, outcome, package};

const fixture_variable: &str = "ANOMALOUS_CONVERSATION_PREFERENCES_FIXTURES";
const required: u64 = authority::console_write | authority::conversation_state_read;

fn check_admission(image: &[u8], probes: &[probe]) -> Result<(), String> {
    let mut validation = validation_workspace::new();
    for ceiling in [
        0,
        authority::console_write,
        authority::conversation_state_read,
        authority::console_write | authority::sidebar_state_read,
        required | authority::sidebar_state_read,
        required | authority::desktop_state_read,
        required | authority::appearance_state_read,
        required | authority::setup_state_read,
        required | authority::setup_state_write,
        required | authority::wall_clock_read,
    ] {
        ensure(
            conversation::admit(image, ceiling, &mut validation).err()
                == Some(admission_error::ceiling),
            format!("conversation admission did not reject ceiling {ceiling:#x}"),
        )?;
        for probe in probes {
            probe.denied(image, ceiling)?;
        }
    }
    ensure(
        sidebar::admit(
            image,
            authority::console_write | authority::sidebar_state_read,
            &mut validation,
        )
        .is_err()
            && desktop::admit(
                image,
                authority::console_write | authority::desktop_state_read,
                &mut validation,
            )
            .is_err()
            && appearance::admit(
                image,
                authority::console_write | authority::appearance_state_read,
                &mut validation,
            )
            .is_err(),
        "another preference profile accepted the conversation image",
    )?;
    let mut altered = image.to_vec();
    *altered.last_mut().ok_or("empty conversation image")? ^= 1;
    ensure(
        conversation::admit(&altered, required, &mut validation).err()
            == Some(admission_error::identity),
        "conversation admission did not check the edition digest",
    )?;
    for probe in probes {
        probe.invalid_image(&altered)?;
        probe.check_framing(image)?;
    }
    Ok(())
}

fn check_limits<'a>(
    admitted: &admitted_program<'a, '_>,
    workspace: &mut execution_workspace<'a>,
    full: &case<'_>,
    steps: usize,
    image: &[u8],
    probes: &[probe],
) -> Result<(), String> {
    let budget = full.budget;
    let ordinary = limits {
        output_bytes: flow::maximum_preference_output_bytes,
        ..budget
    };
    check_console_only(admitted, workspace, ordinary)?;
    case {
        name: "legacy preference entry",
        expected: expected::stopped(execution_error::authority),
        budget: ordinary,
        reads: 0,
        ..*full
    }
    .verify(preference_kind::conversation, admitted, workspace)?;
    for other in [
        preference_kind::appearance,
        preference_kind::desktop,
        preference_kind::sidebar,
    ] {
        case {
            name: "wrong snapshot provider",
            expected: expected::stopped(execution_error::service),
            ..*full
        }
        .verify_extended(other, admitted, workspace)?;
    }
    // Whitespace extends the input to a full page without changing the reply.
    let Ok(Some(snapshot)) = full.contents else {
        return Err("missing conversation boundary snapshot".into());
    };
    let mut padded = [b' '; flow::maximum_preference_state_bytes];
    padded[..snapshot.len()].copy_from_slice(snapshot);
    let oversized = [b' '; flow::maximum_preference_state_bytes + 1];
    for test in [
        case {
            name: "full input and reply",
            contents: Ok(Some(&padded)),
            ..*full
        },
        case {
            name: "oversized input",
            contents: Ok(Some(&oversized)),
            expected: expected::stopped(execution_error::service),
            ..*full
        },
        case {
            name: "malformed UTF-8",
            contents: Ok(Some(&[0xff])),
            expected: expected::stopped(execution_error::service),
            ..*full
        },
        case {
            name: "refused read",
            contents: Err(service_error::refused),
            expected: expected::stopped(execution_error::service),
            ..*full
        },
        case {
            name: "short output",
            budget: limits {
                output_bytes: budget.output_bytes - 1,
                ..budget
            },
            expected: expected::stopped(execution_error::output_limit),
            ..*full
        },
        case {
            name: "invalid output budget",
            budget: limits {
                output_bytes: budget.output_bytes + 1,
                ..budget
            },
            expected: expected::stopped(execution_error::invalid_limits),
            reads: 0,
            ..*full
        },
        case {
            name: "invalid fuel budget",
            budget: limits {
                instructions: budget.instructions + 1,
                ..budget
            },
            expected: expected::stopped(execution_error::invalid_limits),
            reads: 0,
            ..*full
        },
        case {
            name: "no fuel",
            budget: limits {
                instructions: 0,
                ..budget
            },
            expected: expected::stopped(execution_error::instruction_limit),
            reads: 0,
            ..*full
        },
        case {
            name: "fuel after read",
            budget: limits {
                instructions: 256,
                ..budget
            },
            expected: expected::stopped(execution_error::instruction_limit),
            ..*full
        },
        case {
            name: "fuel after staged write",
            budget: limits {
                instructions: steps - 1,
                ..budget
            },
            expected: expected::exhausted_after_write(full.expected.bytes()),
            ..*full
        },
        case {
            name: "full response with exact fuel after refusal",
            budget: limits {
                instructions: steps,
                ..budget
            },
            ..*full
        },
    ] {
        let reference = test.verify_extended(preference_kind::conversation, admitted, workspace)?;
        for probe in probes {
            probe.compare(image, &test, reference)?;
        }
    }
    Ok(())
}

pub(super) fn prepare_program<'a>(
    source: &'a [u8],
    validation: &mut validation_workspace<'a>,
) -> Result<Vec<u8>, String> {
    let mut image = vec![0; conversation::maximum_image_bytes];
    let size = conversation::encode(source, &mut image, validation)
        .map_err(|error| format!("derive conversation package: {error:?}"))?;
    image.truncate(size);
    package.verify(&image)?;
    Ok(image)
}

fn prove(directory: &Path, standalone: bool) -> Result<(), String> {
    let source = edition.read(directory)?;
    let mut validation = validation_workspace::new();
    let image = prepare_program(&source, &mut validation)?;
    let probes = if standalone {
        vec![
            probe::build(preference_kind::conversation)?,
            probe::build_shared_conversation()?,
        ]
    } else {
        Vec::new()
    };
    check_admission(&image, &probes)?;
    let admitted = conversation::admit(&image, required, &mut validation)
        .map_err(|error| format!("admit conversation package: {error:?}"))?;
    ensure(
        admitted.profile() == 60
            && admitted.edition() == source
            && admitted.identity() == anomalous_program_manifest::sha256(&source)
            && admitted.required_services() == 4097
            && admitted.granted_services() == required,
        "conversation admission changed the profile, edition or service set",
    )?;
    let mut workspace = execution_workspace::new();
    let budget = limits {
        instructions: flow::maximum_conversation_steps,
        output_bytes: flow::maximum_conversation_output_bytes,
        ..limits::default()
    };

    // Keep the same plan and scratch across successes, application errors
    // and service refusals. Reopen the absent case after both overflow cases.
    for capture in cases.iter().chain([&cases[0]]) {
        let input = capture
            .snapshot
            .as_ref()
            .map(|pin| pin.read(directory))
            .transpose()?;
        let linux = capture.response.read(directory)?;
        let (expected, line) = match capture.outcome {
            outcome::returned => (expected::response(&linux), 12),
            // The local witness returns a code for each Linux HTTP 422 class.
            outcome::malformed => (expected::rejected(42), 14),
            outcome::invalid => (expected::rejected(43), 15),
            outcome::oversized => {
                ensure(
                    linux.len() > budget.output_bytes,
                    "expected an oversized Linux reply",
                )?;
                (expected::stopped(execution_error::output_limit), 15)
            }
        };
        let test = case {
            name: capture.name,
            contents: Ok(input.as_deref()),
            expected,
            budget,
            reads: 1,
        };
        let result =
            test.verify_extended(preference_kind::conversation, &admitted, &mut workspace)?;
        ensure(
            result.statistics.instructions == capture.steps && result.line == line,
            format!("conversation {} terminal position changed", capture.name),
        )?;
        for probe in &probes {
            probe.compare(&image, &test, result)?;
        }
        if expected.bytes().len() == budget.output_bytes {
            check_limits(
                &admitted,
                &mut workspace,
                &test,
                capture.steps,
                &image,
                &probes,
            )?;
        }
    }
    println!(
        "profile 60 host workspaces use {} bytes for validation and {} for execution",
        size_of_val(&validation),
        size_of_val(&workspace)
    );
    Ok(())
}

pub(super) fn run(standalone: bool) -> Result<(), String> {
    run_proof("conversation", fixture_variable, move |directory| {
        prove(directory, standalone)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_matrix_distinguishes_absence_and_both_sides_of_the_reply_limit() {
        let mut names = std::collections::BTreeSet::new();
        let mut outcomes = [0; 4];
        assert!(cases[0].snapshot.is_none());
        for entry in &cases {
            assert!(names.insert(entry.name));
            assert_eq!(entry.snapshot.is_none(), entry.name == "absent");
            assert_eq!(entry.response.file, format!("{}.response.body", entry.name));
            if let Some(input) = &entry.snapshot {
                assert_eq!(input.file, format!("{}.snapshot.json", entry.name));
                assert!(input.bytes <= flow::maximum_preference_state_bytes);
                assert_eq!(input.bytes == 0, entry.name == "empty");
            }
            assert!((1..=flow::maximum_conversation_steps).contains(&entry.steps));
            assert_eq!(
                entry.response.bytes > flow::maximum_conversation_output_bytes,
                entry.outcome == outcome::oversized
            );
            outcomes[match entry.outcome {
                outcome::returned => 0,
                outcome::malformed => 1,
                outcome::invalid => 2,
                outcome::oversized => 3,
            }] += 1;
        }
        assert_eq!(outcomes, [14, 2, 6, 2]);
        for width in [512, 513, 2048, 2049] {
            assert!(cases.iter().any(|entry| {
                entry.name == format!("boundary-{width}") && entry.response.bytes == width
            }));
        }
    }
}
