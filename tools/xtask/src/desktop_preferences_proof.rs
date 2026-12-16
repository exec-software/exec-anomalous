//! Execute the release-derived desktop query against independent Linux captures.
//! Only the caller has the expected replies. The program gets one scoped read.
use super::*;
use anomalous_program_executor::{
    error as execution_error,
    flow::{self, execution_workspace, limits},
    service_error,
};
use anomalous_program_flow::{
    authority, preference_kind, preference_response::desktop, validation_workspace,
};
use native_setup_state_smoke::pinned_input;
use preference_proof::{case, check_console_only, ensure, expected, probe, run_proof};

const fixture_variable: &str = "ANOMALOUS_DESKTOP_PREFERENCES_FIXTURES";
const required: u64 = authority::console_write | authority::desktop_state_read;
pub(super) const edition: pinned_input = pinned_input {
    file: "desktop-text.nil",
    bytes: 176376,
    sha256: "0d8ee6d2982bd1c1f15ea38c29f9110a1aacad2efa6c947f8c1db7c676c9ef8c",
};
pub(super) const package: pinned_input = pinned_input {
    file: "desktop.re",
    bytes: 176577,
    sha256: "36371751653adde196803a98827927d9b776a679df12e5a583c35fcdbf077d9d",
};
pub(super) const absent_reply: pinned_input = pinned_input {
    file: "absent.response.body",
    bytes: 310,
    sha256: "043d1a5700474ed9eea2f4a6e34784bfc021094cc20b401359e09858889b671f",
};
pub(super) const malformed_reply: pinned_input = pinned_input {
    file: "malformed.response.body",
    ..absent_reply
};
pub(super) const saved_reply: pinned_input = pinned_input {
    file: "stored.response.body",
    bytes: 333,
    sha256: "70361c0ea0d84fed14b2ee384a62b2eea291a7d2df622f24be6c3fa80c29ecfe",
};
pub(super) const saved_snapshot: pinned_input = pinned_input {
    file: "stored.snapshot.json",
    bytes: 365,
    sha256: "1e2bc4468a8605312e695febe539aa06d2c63dba48bbb0d15b40267b7af2ad36",
};
pub(super) const malformed_snapshot: pinned_input = pinned_input {
    file: "malformed.snapshot.json",
    bytes: 1,
    sha256: "021fb596db81e6d02bf3d2586ee3981fe519f275c0ac9ca76bbcf2ebb4097d96",
};

pub(super) fn prepare_program<'a>(
    source: &'a [u8],
    validation: &mut validation_workspace<'a>,
) -> Result<Vec<u8>, String> {
    let mut image = vec![0; desktop::maximum_image_bytes];
    let size = desktop::encode(source, &mut image, validation)
        .map_err(|error| format!("derive desktop preferences package: {error:?}"))?;
    image.truncate(size);
    package.verify(&image)?;
    Ok(image)
}

fn prove(directory: &Path, standalone: bool) -> Result<(), String> {
    let source = edition.read(directory)?;
    let default = absent_reply.read(directory)?;
    let stored = saved_reply.read(directory)?;
    let malformed = malformed_reply.read(directory)?;
    let saved = saved_snapshot.read(directory)?;
    let invalid = malformed_snapshot.read(directory)?;
    let mut validation = validation_workspace::new();
    let image = prepare_program(&source, &mut validation)?;
    let probe = standalone
        .then(|| probe::build(preference_kind::desktop))
        .transpose()?;
    for ceiling in [
        authority::console_write,
        authority::desktop_state_read,
        required | authority::appearance_state_read,
        required | authority::setup_state_read,
    ] {
        ensure(
            desktop::admit(&image, ceiling, &mut validation).err()
                == Some(anomalous_program_flow::error::ceiling),
            format!("desktop admission did not reject ceiling {ceiling:#x}"),
        )?;
        if let Some(probe) = &probe {
            probe.denied(&image, ceiling)?;
        }
    }
    let admitted = desktop::admit(&image, required, &mut validation)
        .map_err(|error| format!("admit desktop preferences package: {error:?}"))?;
    ensure(
        admitted.profile() == 58
            && admitted.edition() == source
            && admitted.identity() == anomalous_program_manifest::sha256(&source)
            && admitted.required_services() == required
            && admitted.granted_services() == required,
        "desktop admission changed the edition or its service set",
    )?;
    let mut workspace = execution_workspace::new();
    let budget = limits {
        output_bytes: flow::maximum_preference_output_bytes,
        ..limits::default()
    };
    check_console_only(&admitted, &mut workspace, budget)?;
    let absent = case {
        name: "absent",
        contents: Ok(None),
        budget,
        expected: expected::response(&default),
        reads: 1,
    };
    let present = case {
        name: "stored",
        contents: Ok(Some(&saved)),
        expected: expected::response(&stored),
        ..absent
    };
    // Share both the admission and the workspaces across successes and failures.
    for test in [
        &absent,
        &present,
        &case {
            name: "malformed",
            contents: Ok(Some(&invalid)),
            expected: expected::response(&malformed),
            ..absent
        },
        &case {
            name: "refused",
            contents: Err(service_error::refused),
            expected: expected::stopped(execution_error::service),
            ..absent
        },
        &case {
            name: "short output",
            budget: limits {
                output_bytes: stored.len() - 1,
                ..budget
            },
            expected: expected::stopped(execution_error::output_limit),
            ..present
        },
        &case {
            name: "invalid budget",
            budget: limits {
                output_bytes: budget.output_bytes + 1,
                ..budget
            },
            expected: expected::stopped(execution_error::invalid_limits),
            reads: 0,
            ..present
        },
        &case {
            name: "fuel after read",
            budget: limits {
                instructions: 4096,
                ..budget
            },
            expected: expected::stopped(execution_error::instruction_limit),
            ..present
        },
        &case {
            name: "no fuel",
            budget: limits {
                instructions: 0,
                ..budget
            },
            expected: expected::stopped(execution_error::instruction_limit),
            reads: 0,
            ..present
        },
        &case {
            name: "reopened",
            ..present
        },
    ] {
        let reference = test.verify(preference_kind::desktop, &admitted, &mut workspace)?;
        if let Some(probe) = &probe {
            probe.compare(&image, test, reference)?;
        }
    }
    println!(
        "profile 58 host workspaces use {} bytes for validation and {} for execution",
        size_of_val(&validation),
        size_of_val(&workspace)
    );
    Ok(())
}

pub(super) fn run(standalone: bool) -> Result<(), String> {
    run_proof("desktop", fixture_variable, move |directory| {
        prove(directory, standalone)
    })
}
