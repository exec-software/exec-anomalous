//! Qualify the release-derived read-only sidebar query on the host.
//! The original renderer envelopes are separate, independently pinned inputs.
use super::*;
use anomalous_program_executor::{
    error as execution_error,
    flow::{self, execution_workspace, limits},
    service_error,
};
use anomalous_program_flow::{
    authority, error as admission_error, preference_kind,
    preference_response::{appearance, desktop, sidebar},
    validation_workspace,
};
use native_setup_state_smoke::pinned_input;
use preference_proof::{case, check_console_only, ensure, expected, probe, run_proof};

const fixture_variable: &str = "ANOMALOUS_SIDEBAR_PREFERENCES_FIXTURES";
const required: u64 = authority::console_write | authority::sidebar_state_read;
pub(super) const edition: pinned_input = pinned_input {
    file: "sidebar-text.nil",
    bytes: 111415,
    sha256: "93c35b6970074c94e6fd7b4919e72b3aabf9307e5ddfa09acac3431220a8a3c4",
};
pub(super) const package: pinned_input = pinned_input {
    file: "sidebar.re",
    bytes: 111616,
    sha256: "6073868b8ad697ca73c22d12beb02f44f36488a9cd87af038a4e9d801d5814d7",
};
pub(super) const absent_reply: pinned_input = pinned_input {
    file: "absent.response.body",
    bytes: 352,
    sha256: "fc98f1181ff48b9cc60787a69add2b90e9b7e18b044debde90f60878918c958c",
};
pub(super) const saved_snapshot: pinned_input = pinned_input {
    file: "stored.snapshot.json",
    bytes: 454,
    sha256: "b46087e063037adb1a6e57f7616755ee9395f672b7b85911d6017d370e1a0247",
};
pub(super) const saved_reply: pinned_input = pinned_input {
    file: "stored.response.body",
    bytes: 474,
    sha256: "08d1783dceb9aa454d8204c798e746dd7869169d5713af9f2f22b481675127c1",
};
pub(super) const nested_snapshot: pinned_input = pinned_input {
    file: "nested-unicode-trim.snapshot.json",
    bytes: 369,
    sha256: "ecb85dc488614b460789d9b26e6c59d24349413ec6310f0cb067fbf71f7df6cd",
};
pub(super) const nested_reply: pinned_input = pinned_input {
    file: "nested-unicode-trim.response.body",
    bytes: 409,
    sha256: "0c377528cdd47372792429b56aa216e867b11a1c07c97c7678ecf0c6ac8649b4",
};
pub(super) const six_projects_snapshot: pinned_input = pinned_input {
    file: "reversed-6.snapshot.json",
    bytes: 455,
    sha256: "20f78dd37096d7e91effcb21de87487c2ccdf4174a8439d9788780c4072bebf2",
};
pub(super) const six_projects_reply: pinned_input = pinned_input {
    file: "reversed-6.response.body",
    bytes: 476,
    sha256: "d9c16af6441d50216172051f48837e79190d451aae180820d95168b9ef31a69f",
};
pub(super) const malformed_snapshot: pinned_input = pinned_input {
    file: "malformed.snapshot.json",
    bytes: 1,
    sha256: "021fb596db81e6d02bf3d2586ee3981fe519f275c0ac9ca76bbcf2ebb4097d96",
};
pub(super) const unsupported_snapshot: pinned_input = pinned_input {
    file: "invalid.snapshot.json",
    bytes: 454,
    sha256: "99c332698f9bbc573bcf88ae40858439e82cbd30c5b9796a0b1020cd9d1534e1",
};
pub(super) const cyclic_snapshot: pinned_input = pinned_input {
    file: "invalid-project.snapshot.json",
    bytes: 460,
    sha256: "ab756bc15b4060647ed69fe28d613cf6ae1805198fb1410f26e47b7653b9223a",
};
pub(super) const boundary_snapshot: pinned_input = pinned_input {
    file: "boundary-512.snapshot.json",
    bytes: 492,
    sha256: "189a890da8a459c17a02078bfda40196e9f2dc9c3a7e3bd93c92bff0d0b21772",
};
pub(super) const boundary_reply: pinned_input = pinned_input {
    file: "boundary-512.response.body",
    bytes: 512,
    sha256: "a7e871fd55a34be033d14f03dfc6fbd4c5d572007b8a616b200dcad89865b92f",
};
pub(super) const oversized_reply_snapshot: pinned_input = pinned_input {
    file: "output-limit.snapshot.json",
    bytes: 493,
    sha256: "df32b7c5a596fc1f56285e81abdb7bfafc873aaed88943d0bde51bd53bd76a5c",
};

fn check_admission(image: &[u8], standalone: Option<&probe>) -> Result<(), String> {
    let mut validation = validation_workspace::new();
    for ceiling in [
        authority::console_write,
        authority::sidebar_state_read,
        required | authority::appearance_state_read,
        required | authority::desktop_state_read,
        required | authority::setup_state_read,
        required | authority::setup_state_write,
    ] {
        ensure(
            sidebar::admit(image, ceiling, &mut validation).err() == Some(admission_error::ceiling),
            format!("sidebar admission did not reject ceiling {ceiling:#x}"),
        )?;
        if let Some(probe) = standalone {
            probe.denied(image, ceiling)?;
        }
    }
    ensure(
        desktop::admit(
            image,
            authority::desktop_state_read | authority::console_write,
            &mut validation,
        )
        .is_err()
            && appearance::admit(
                image,
                authority::appearance_state_read | authority::console_write,
                &mut validation,
            )
            .is_err(),
        "another preference profile accepted the sidebar image",
    )?;
    let mut changed = image.to_vec();
    *changed.last_mut().ok_or("empty sidebar image")? ^= 1;
    ensure(
        sidebar::admit(&changed, required, &mut validation).err()
            == Some(admission_error::identity),
        "sidebar admission did not check the edition digest",
    )?;
    if let Some(probe) = standalone {
        probe.invalid_image(&changed)?;
    }
    Ok(())
}

pub(super) fn prepare_program<'a>(
    source: &'a [u8],
    validation: &mut validation_workspace<'a>,
) -> Result<Vec<u8>, String> {
    let mut image = vec![0; sidebar::maximum_image_bytes];
    let size = sidebar::encode(source, &mut image, validation)
        .map_err(|error| format!("derive sidebar package: {error:?}"))?;
    image.truncate(size);
    package.verify(&image)?;
    Ok(image)
}

fn prove(directory: &Path, standalone: bool) -> Result<(), String> {
    let source = edition.read(directory)?;
    let default = absent_reply.read(directory)?;
    let saved = saved_snapshot.read(directory)?;
    let stored = saved_reply.read(directory)?;
    let nested = nested_snapshot.read(directory)?;
    let unicode = nested_reply.read(directory)?;
    let six_projects = six_projects_snapshot.read(directory)?;
    let six_reply = six_projects_reply.read(directory)?;
    let malformed = malformed_snapshot.read(directory)?;
    let unsupported = unsupported_snapshot.read(directory)?;
    let cyclic = cyclic_snapshot.read(directory)?;
    let boundary = boundary_snapshot.read(directory)?;
    let full = boundary_reply.read(directory)?;
    let too_large = oversized_reply_snapshot.read(directory)?;
    let mut validation = validation_workspace::new();
    let image = prepare_program(&source, &mut validation)?;
    let probe = standalone
        .then(|| probe::build(preference_kind::sidebar))
        .transpose()?;
    check_admission(&image, probe.as_ref())?;
    let admitted = sidebar::admit(&image, required, &mut validation)
        .map_err(|error| format!("admit sidebar package: {error:?}"))?;
    ensure(
        admitted.profile() == 59
            && admitted.edition() == source
            && admitted.identity() == anomalous_program_manifest::sha256(&source)
            && admitted.required_services() == required
            && admitted.granted_services() == required,
        "sidebar admission changed the edition or its service set",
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
    let mut padded = saved.clone();
    padded.resize(flow::maximum_preference_state_bytes, b' ');
    let oversized = [0; flow::maximum_preference_state_bytes + 1];

    // All cases share the admitted plan and scratch. A rejected document must
    // leave neither a partial envelope nor state visible to a subsequent read.
    for test in [
        &absent,
        &present,
        &case {
            name: "nested Unicode projects",
            contents: Ok(Some(&nested)),
            expected: expected::response(&unicode),
            ..absent
        },
        // This small document exhausts the ordinary 128 array descriptors.
        // Each child precedes its parent, so all links need resolving.
        &case {
            name: "six projects in reverse order",
            contents: Ok(Some(&six_projects)),
            expected: expected::response(&six_reply),
            ..absent
        },
        &case {
            name: "empty document",
            contents: Ok(Some(&[])),
            expected: expected::rejected(42),
            ..absent
        },
        &case {
            name: "malformed",
            contents: Ok(Some(&malformed)),
            expected: expected::rejected(42),
            ..absent
        },
        &case {
            name: "unsupported version",
            contents: Ok(Some(&unsupported)),
            expected: expected::rejected(43),
            ..absent
        },
        &case {
            name: "project cycle",
            contents: Ok(Some(&cyclic)),
            expected: expected::rejected(44),
            ..absent
        },
        &case {
            name: "full snapshot",
            contents: Ok(Some(&padded)),
            ..present
        },
        &case {
            name: "oversized snapshot",
            contents: Ok(Some(&oversized)),
            expected: expected::stopped(execution_error::service),
            ..absent
        },
        &case {
            name: "refused",
            contents: Err(service_error::refused),
            expected: expected::stopped(execution_error::service),
            ..absent
        },
        &case {
            name: "512-byte response",
            contents: Ok(Some(&boundary)),
            expected: expected::response(&full),
            ..absent
        },
        &case {
            name: "513-byte response",
            contents: Ok(Some(&too_large)),
            expected: expected::stopped(execution_error::output_limit),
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
            // One instruction short of the pinned saved query's return.
            name: "fuel after staged write",
            budget: limits {
                instructions: 21_536,
                ..budget
            },
            expected: expected::exhausted_after_write(&stored),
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
        &case {
            name: "absent again",
            ..absent
        },
    ] {
        let reference = test.verify(preference_kind::sidebar, &admitted, &mut workspace)?;
        if let Some(probe) = &probe {
            probe.compare(&image, test, reference)?;
        }
    }
    println!(
        "profile 59 host workspaces use {} bytes for validation and {} for execution",
        size_of_val(&validation),
        size_of_val(&workspace)
    );
    Ok(())
}

pub(super) fn run(standalone: bool) -> Result<(), String> {
    run_proof("sidebar", fixture_variable, move |directory| {
        prove(directory, standalone)
    })
}
