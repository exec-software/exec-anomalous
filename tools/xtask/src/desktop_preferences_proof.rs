//! Execute the release-derived desktop query against independent Linux captures.
//! Only the caller has the expected replies. The program gets one scoped read.
use super::*;
use anomalous_program_executor::{
    console_request, console_sink, error as execution_error,
    flow::{
        self, execution_workspace, limits, preference_state_provider, preference_state_request,
    },
    service_error,
};
use anomalous_program_flow::{
    admitted_program, authority, preference_kind, preference_response::desktop,
    validation_workspace,
};
use native_setup_state_smoke::pinned_input;
use std::cell::Cell;

mod freestanding;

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

fn ensure(condition: bool, message: impl Into<String>) -> Result<(), String> {
    if !condition {
        return Err(message.into());
    }
    Ok(())
}

struct snapshot<'a> {
    identity: [u8; 32],
    reads: &'a Cell<usize>,
    contents: Result<Option<&'a [u8]>, service_error>,
}

impl preference_state_provider for snapshot<'_> {
    fn read(
        &mut self,
        request: preference_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, service_error> {
        self.reads.set(self.reads.get() + 1);
        if self.reads.get() != 1
            || request.edition_identity() != self.identity
            || request.preference() != preference_kind::desktop
            || request.sequence() != 1
            || destination.len() != flow::maximum_preference_state_bytes
        {
            return Err(service_error::refused);
        }
        let Some(bytes) = self.contents? else {
            return Ok(None);
        };
        destination
            .get_mut(..bytes.len())
            .ok_or(service_error::refused)?
            .copy_from_slice(bytes);
        Ok(Some(bytes.len()))
    }
}

struct reply<'a> {
    identity: [u8; 32],
    reads: &'a Cell<usize>,
    writes: usize,
    bytes: Vec<u8>,
}

impl console_sink for reply<'_> {
    fn write(&mut self, request: console_request<'_>) -> Result<(), service_error> {
        self.writes += 1;
        if self.reads.get() != 1
            || self.writes != 1
            || request.sequence() != 1
            || request.edition_identity() != self.identity
            || request.bytes().is_empty()
            || request.bytes().len() > flow::maximum_preference_output_bytes
        {
            return Err(service_error::refused);
        }
        self.bytes.extend_from_slice(request.bytes());
        Ok(())
    }
}

struct case<'a> {
    name: &'static str,
    contents: Result<Option<&'a [u8]>, service_error>,
    budget: limits,
    expected: Result<&'a [u8], execution_error>,
    reads: usize,
}

impl case<'_> {
    fn verify<'a>(
        &self,
        admitted: &admitted_program<'a, '_>,
        workspace: &mut execution_workspace<'a>,
    ) -> Result<anomalous_program_executor::execution, String> {
        let identity = admitted.identity();
        let reads = Cell::new(0);
        let mut provider = snapshot {
            identity,
            reads: &reads,
            contents: self.contents,
        };
        let mut sink = reply {
            identity,
            reads: &reads,
            writes: 0,
            bytes: Vec::new(),
        };
        let result = flow::execute_with_preference_state(
            admitted,
            self.budget,
            workspace,
            &mut sink,
            &mut provider,
        );
        let expected = self.expected.unwrap_or_default();
        let writes = usize::from(self.expected.is_ok());
        ensure(
            result.outcome == self.expected.map(|_| 0)
                && result.edition_identity == identity
                && reads.get() == self.reads
                && sink.writes == writes
                && result.statistics.console_calls == writes
                && result.statistics.output_bytes == expected.len()
                && sink.bytes == expected,
            format!(
                "desktop {} failed with {:?} on line {} after {} steps, {} reads, {} writes and {} bytes",
                self.name,
                result.outcome,
                result.line,
                result.statistics.instructions,
                reads.get(),
                sink.writes,
                sink.bytes.len()
            ),
        )?;
        println!(
            "desktop {} matched, instructions={}, reads={}, output_bytes={}",
            self.name,
            result.statistics.instructions,
            reads.get(),
            expected.len()
        );
        Ok(result)
    }
}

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
    let probe = standalone.then(freestanding::build).transpose()?;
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
        if let Some(path) = &probe {
            freestanding::denied(path, &image, ceiling)?;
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
    // The generic console-only entry has no preference provider. Check
    // that it cannot bypass the response bound or reach an effect.
    let reads = Cell::new(0);
    let mut sink = reply {
        identity: admitted.identity(),
        reads: &reads,
        writes: 0,
        bytes: Vec::new(),
    };
    let generic = flow::execute(&admitted, limits::default(), &mut workspace, &mut sink);
    ensure(
        generic.outcome == Err(execution_error::invalid_limits)
            && generic.statistics.instructions == 0
            && sink.writes == 0,
        "generic execution accepted an oversized desktop budget",
    )?;
    let absent = case {
        name: "absent",
        contents: Ok(None),
        budget,
        expected: Ok(&default),
        reads: 1,
    };
    let present = case {
        name: "stored",
        contents: Ok(Some(&saved)),
        expected: Ok(&stored),
        ..absent
    };
    // Share both the admission and the workspaces across successes and failures.
    for test in [
        &absent,
        &present,
        &case {
            name: "malformed",
            contents: Ok(Some(&invalid)),
            expected: Ok(&malformed),
            ..absent
        },
        &case {
            name: "refused",
            contents: Err(service_error::refused),
            expected: Err(execution_error::service),
            ..absent
        },
        &case {
            name: "short output",
            budget: limits {
                output_bytes: stored.len() - 1,
                ..budget
            },
            expected: Err(execution_error::output_limit),
            ..present
        },
        &case {
            name: "invalid budget",
            budget: limits {
                output_bytes: budget.output_bytes + 1,
                ..budget
            },
            expected: Err(execution_error::invalid_limits),
            reads: 0,
            ..present
        },
        &case {
            name: "fuel after read",
            budget: limits {
                instructions: 4096,
                ..budget
            },
            expected: Err(execution_error::instruction_limit),
            ..present
        },
        &case {
            name: "no fuel",
            budget: limits {
                instructions: 0,
                ..budget
            },
            expected: Err(execution_error::instruction_limit),
            reads: 0,
            ..present
        },
        &case {
            name: "reopened",
            ..present
        },
    ] {
        let reference = test.verify(&admitted, &mut workspace)?;
        if let Some(path) = &probe {
            freestanding::compare(path, &image, test, reference)?;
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
    let directory = env::var_os(fixture_variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir())
        .ok_or_else(|| {
            format!(
                "set {fixture_variable} to the absolute directory of the pinned desktop fixtures"
            )
        })?;
    thread::Builder::new()
        .name("desktop-preferences-proof".to_owned())
        .stack_size(16 * 1024 * 1024)
        .spawn(move || prove(&directory, standalone))
        .map_err(|error| format!("start desktop preferences proof: {error}"))?
        .join()
        .map_err(|_| "desktop preferences proof panicked".to_owned())?
}
