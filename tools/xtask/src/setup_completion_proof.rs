//! Host proof for the shared Antimatter setup completion paragraphs.
use super::*;
use anomalous_program_executor::{
    console_request, console_sink, error as execution_error, execution,
    flow::{
        self, setup_commit_error, setup_completion_provider, setup_state_provider,
        setup_state_request,
    },
    service_error,
};
use anomalous_program_flow::{setup_response::completion, validation_workspace};
use anomalous_program_manifest::{authority, sha256};
use std::cell::RefCell;
use std::time::SystemTime;

const fixture_variable: &str = "ANOMALOUS_SETUP_COMPLETION_FIXTURES";
const required: u64 = authority::console_write
    | authority::setup_state_read
    | authority::wall_clock_read
    | authority::setup_state_write;
const setup_filename: &str = "setup.json";
const stage_filename: &str = "setup.json.stage";
const snapshot_limit: usize = 4096;

struct pin {
    file: &'static str,
    bytes: usize,
    sha: &'static str,
}

impl pin {
    fn read(&self, directory: &Path) -> Result<Vec<u8>, String> {
        let bytes = native_manifest_smoke::read_bounded(&directory.join(self.file), self.bytes)?;
        self.verify(&bytes)?;
        Ok(bytes)
    }

    fn verify(&self, bytes: &[u8]) -> Result<(), String> {
        let digest = sha256(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        ensure(
            bytes.len() == self.bytes && digest == self.sha,
            format!("setup completion fixture changed: {}", self.file),
        )
    }
}

const edition_pin: pin = pin {
    file: "setup-completion-text.nil",
    bytes: 52889,
    sha: "b458457c9b50f4f23e35c253c27b0b46aafbf8021855cbf7268b1eff035430db",
};
const package_pin: pin = pin {
    file: "derived profile-56 image",
    bytes: 53092,
    sha: "8513672d4a970e85ae1834f06a6716a61d28df51d6423fdc64154cbbb4693f4f",
};
const first_response_pin: pin = pin {
    file: "first-run-complete.response.body",
    bytes: 123,
    sha: "185318501d019e63d750c9307353a3891e6a9f6c16f8383b103dd19f4022579b",
};
const committed_pin: pin = pin {
    file: "first-run-final.setup.json",
    bytes: 102,
    sha: "bb4b1ee419490d891fb3b779e0c356ff8d6d2dfbd0662f5cdac013ec40892da1",
};
const clock_pin: pin = pin {
    file: "first-run-clock-ms.txt",
    bytes: 13,
    sha: "9982d58164ebf8232a8f9fbadc40fa2a8a535c2d612aafb6d2da9af615bd5520",
};
const pending_state_pin: pin = pin {
    file: "pending-initial.setup.json",
    bytes: 169,
    sha: "06fcad8075eb276b0a7592678475c4a3ea1f7ca115cd01ab4f33149ba138fafc",
};
const pending_response_pin: pin = pin {
    file: "pending-complete.response.body",
    bytes: 171,
    sha: "f6187a28f1f7e93f92f907bef8f3cc8a21f5ebf3d45a78c1a9845ba990c13020",
};
const pending_committed_pin: pin = pin {
    file: "pending-final.setup.json",
    bytes: 150,
    sha: "ba74922459f4770792ab12b9c24e5e6e0b55e3583a9aabee43ea3e7e373ccd20",
};
const pending_clock_pin: pin = pin {
    file: "pending-clock-ms.txt",
    bytes: 13,
    sha: "16a9492f51f9936f8e819a5689c0e1748a1b988f6134b35e424fe9dcd7195679",
};
const prior_state_pin: pin = pin {
    file: "already-complete-initial.setup.json",
    bytes: 179,
    sha: "28f2d0773616de62f27e7733b44fe542b5badd68f9415eaa9812c9da6d0e9bef",
};
const prior_response_pin: pin = pin {
    file: "already-complete-complete.response.body",
    bytes: 200,
    sha: "24c060bbdb8c349ede6738443fdd69b17d160dc85a99bee0a839bc74317a9af4",
};

pub(super) struct setup_transition {
    pub(super) initial: Option<Vec<u8>>,
    pub(super) response: Vec<u8>,
    pub(super) committed: Vec<u8>,
    pub(super) clock_ms: i64,
}

pub(super) struct fixtures {
    pub(super) edition: Vec<u8>,
    pub(super) first_run: setup_transition,
    pub(super) saved_pending: setup_transition,
    prior_state: Vec<u8>,
    prior_response: Vec<u8>,
}

impl fixtures {
    pub(super) fn read() -> Result<Self, String> {
        let directory = env::var_os(fixture_variable)
            .map(PathBuf::from)
            .ok_or_else(|| {
                format!("set {fixture_variable} to the absolute pinned fixture directory")
            })?;
        ensure(
            directory.is_absolute() && directory.is_dir(),
            format!("{fixture_variable} must name an existing absolute directory"),
        )?;
        Ok(Self {
            edition: edition_pin.read(&directory)?,
            first_run: setup_transition {
                initial: None,
                response: first_response_pin.read(&directory)?,
                committed: committed_pin.read(&directory)?,
                clock_ms: read_clock(&clock_pin, &directory)?,
            },
            saved_pending: setup_transition {
                initial: Some(pending_state_pin.read(&directory)?),
                response: pending_response_pin.read(&directory)?,
                committed: pending_committed_pin.read(&directory)?,
                clock_ms: read_clock(&pending_clock_pin, &directory)?,
            },
            prior_state: prior_state_pin.read(&directory)?,
            prior_response: prior_response_pin.read(&directory)?,
        })
    }
}

fn read_clock(input: &pin, directory: &Path) -> Result<i64, String> {
    let clock_bytes = input.read(directory)?;
    str::from_utf8(&clock_bytes)
        .ok()
        .and_then(|text| text.parse().ok())
        .filter(|value| *value > 0)
        .ok_or_else(|| {
            format!(
                "the pinned setup clock {} is not a positive millisecond timestamp",
                input.file
            )
        })
}

fn ensure(ok: bool, why: impl Into<String>) -> Result<(), String> {
    if ok { Ok(()) } else { Err(why.into()) }
}

struct scratch_directory(PathBuf);

impl scratch_directory {
    fn create() -> Result<Self, String> {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|error| format!("cannot name isolated setup completion scratch: {error}"))?
            .as_nanos();
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        for attempt in 0..32 {
            let path = env::temp_dir().join(format!(
                "anomalous-setup-completion-{}-{nonce}-{attempt}",
                std::process::id()
            ));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => {
                    return Err(format!(
                        "cannot create isolated setup completion scratch: {error}"
                    ));
                }
            }
        }
        Err("all isolated setup completion scratch names collided".into())
    }

    fn object(&self) -> PathBuf {
        self.0.join(setup_filename)
    }

    fn staged(&self) -> PathBuf {
        self.0.join(stage_filename)
    }

    fn read_snapshot(&self) -> Result<Option<Vec<u8>>, String> {
        let path = self.object();
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("cannot inspect setup proof state: {error}")),
        };
        ensure(
            metadata.is_file(),
            "setup proof state must be a regular file",
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            ensure(
                metadata.permissions().mode() & 0o777 == 0o600 && metadata.nlink() == 1,
                "setup proof state must have a single link and mode 0600",
            )?;
        }
        native_manifest_smoke::read_bounded(&path, snapshot_limit).map(Some)
    }

    fn verify_snapshot(&self, expected: Option<&[u8]>) -> Result<(), String> {
        ensure(
            self.read_snapshot()?.as_deref() == expected,
            "reopened setup proof state differs from expected bytes",
        )?;
        let entries = fs::read_dir(&self.0)
            .and_then(|entries| entries.collect::<Result<Vec<_>, _>>())
            .map_err(|error| format!("cannot list isolated setup proof state: {error}"))?;
        ensure(
            entries.len() == usize::from(expected.is_some())
                && entries
                    .iter()
                    .all(|entry| entry.file_name() == setup_filename),
            "isolated setup completion left an unexpected file",
        )
    }

    fn commit(
        &self,
        bytes: &[u8],
        mode: commit_mode,
        effects: &RefCell<Vec<effect>>,
    ) -> Result<(), setup_commit_error> {
        if bytes.is_empty() || bytes.len() > snapshot_limit || str::from_utf8(bytes).is_err() {
            return Err(setup_commit_error::refused);
        }
        let directory = File::open(&self.0).map_err(|_| setup_commit_error::refused)?;
        let staged = self.staged();
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&staged)
            .map_err(|_| setup_commit_error::refused)?;
        let cleanup = staged_file(staged);
        file.write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(|_| setup_commit_error::refused)?;
        drop(file);
        effects.borrow_mut().push(effect::staged);
        if mode == commit_mode::refuse_before_rename {
            return Err(setup_commit_error::refused);
        }
        fs::rename(&cleanup.0, self.object()).map_err(|_| setup_commit_error::refused)?;
        effects.borrow_mut().push(effect::published);
        if mode == commit_mode::uncertain_after_rename {
            return Err(setup_commit_error::outcome_unknown);
        }
        directory
            .sync_all()
            .map_err(|_| setup_commit_error::outcome_unknown)?;
        effects.borrow_mut().push(effect::durable);
        Ok(())
    }
}

impl Drop for scratch_directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct staged_file(PathBuf);

impl Drop for staged_file {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum commit_mode {
    normal,
    refuse_before_rename,
    uncertain_after_rename,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum effect {
    read,
    clock,
    commit,
    staged,
    published,
    durable,
    console,
}

struct scope<'a> {
    directory: &'a scratch_directory,
    edition: [u8; 32],
    clock: i64,
    commit_mode: commit_mode,
    effects: &'a RefCell<Vec<effect>>,
}

impl scope<'_> {
    fn accepts(&self, request: setup_state_request) -> bool {
        request.edition_identity() == self.edition && request.sequence() == 1
    }
}

impl setup_state_provider for scope<'_> {
    fn read(
        &mut self,
        request: setup_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, service_error> {
        self.effects.borrow_mut().push(effect::read);
        if !self.accepts(request) || destination.len() != snapshot_limit {
            return Err(service_error::refused);
        }
        let bytes = self
            .directory
            .read_snapshot()
            .map_err(|_| service_error::refused)?;
        Ok(bytes.map(|value| {
            destination[..value.len()].copy_from_slice(&value);
            value.len()
        }))
    }
}

impl setup_completion_provider for scope<'_> {
    fn read_wall_clock(&mut self, request: setup_state_request) -> Result<i64, service_error> {
        self.effects.borrow_mut().push(effect::clock);
        if !self.accepts(request) {
            return Err(service_error::refused);
        }
        Ok(self.clock)
    }

    fn commit(
        &mut self,
        request: setup_state_request,
        bytes: &[u8],
    ) -> Result<(), setup_commit_error> {
        self.effects.borrow_mut().push(effect::commit);
        if !self.accepts(request) {
            return Err(setup_commit_error::refused);
        }
        self.directory.commit(bytes, self.commit_mode, self.effects)
    }
}

struct console<'a> {
    edition: [u8; 32],
    effects: &'a RefCell<Vec<effect>>,
    bytes: Vec<u8>,
}

impl console_sink for console<'_> {
    fn write(&mut self, request: console_request<'_>) -> Result<(), service_error> {
        self.effects.borrow_mut().push(effect::console);
        if request.edition_identity() != self.edition
            || request.sequence() != 1
            || !self.bytes.is_empty()
        {
            return Err(service_error::refused);
        }
        self.bytes.extend_from_slice(request.bytes());
        Ok(())
    }
}

struct observation {
    execution: execution,
    output: Vec<u8>,
    effects: Vec<effect>,
}

impl observation {
    fn verify(
        &self,
        label: &str,
        outcome: Result<i64, execution_error>,
        output: &[u8],
        effects: &[effect],
    ) -> Result<(), String> {
        ensure(
            self.execution.outcome == outcome,
            format!(
                "{label}: unexpected execution outcome {:?}",
                self.execution.outcome
            ),
        )?;
        ensure(
            self.effects == effects,
            format!("{label}: unexpected setup effect order {:?}", self.effects),
        )?;
        ensure(
            self.output == output,
            format!("{label}: output differs from its expected exact bytes"),
        )?;
        let stats = self.execution.statistics;
        ensure(
            stats.console_calls == usize::from(!output.is_empty())
                && stats.output_bytes == output.len(),
            format!("{label}: executor console accounting differs from observed output"),
        )
    }
}

struct completion_proof<'a> {
    image: Vec<u8>,
    fixtures: &'a fixtures,
    identity: [u8; 32],
}

pub(super) fn encode_pinned_edition(edition: &[u8]) -> Result<Vec<u8>, String> {
    let mut workspace = validation_workspace::new();
    let mut image = vec![0; completion::maximum_image_bytes];
    let encoded = completion::encode(edition, &mut image, &mut workspace).map_err(|error| {
        format!(
            "package the pinned setup completion edition: {}",
            error.as_str()
        )
    })?;
    image.truncate(encoded);
    package_pin.verify(&image)?;
    Ok(image)
}

impl<'a> completion_proof<'a> {
    fn new(fixtures: &'a fixtures) -> Result<Self, String> {
        let image = encode_pinned_edition(&fixtures.edition)?;
        Ok(Self {
            image,
            fixtures,
            identity: sha256(&fixtures.edition),
        })
    }

    fn execute(
        &self,
        directory: &scratch_directory,
        clock_ms: i64,
        mode: commit_mode,
    ) -> Result<observation, String> {
        let mut validation = validation_workspace::new();
        let admitted = completion::admit(&self.image, required, &mut validation)
            .map_err(|error| format!("admit the setup completion edition: {}", error.as_str()))?;
        ensure(
            admitted.identity() == self.identity
                && admitted.required_services() == required
                && admitted.granted_services() == required,
            "the admitted setup completion witness changed identity or grant scope",
        )?;
        let mut workspace = flow::execution_workspace::new();
        let effects = RefCell::new(Vec::new());
        let mut provider = scope {
            directory,
            edition: self.identity,
            clock: clock_ms,
            commit_mode: mode,
            effects: &effects,
        };
        let mut sink = console {
            edition: self.identity,
            effects: &effects,
            bytes: Vec::new(),
        };
        let execution = flow::execute_with_setup_completion(
            &admitted,
            flow::limits {
                instructions: 4096,
                frames: 16,
                output_bytes: 256,
            },
            &mut workspace,
            &mut sink,
            &mut provider,
        );
        ensure(
            execution.edition_identity == self.identity,
            "the executor used a different edition identity",
        )?;
        Ok(observation {
            execution,
            output: sink.bytes,
            effects: effects.into_inner(),
        })
    }

    fn verify_ceiling_denials(&self) -> Result<(), String> {
        let mut validation = validation_workspace::new();
        for absent in [
            authority::console_write,
            authority::setup_state_read,
            authority::wall_clock_read,
            authority::setup_state_write,
        ] {
            ensure(
                completion::admit(&self.image, required & !absent, &mut validation).err()
                    == Some(anomalous_program_flow::error::ceiling),
                format!("setup completion did not refuse missing authority bit {absent:#x}"),
            )?;
        }
        Ok(())
    }

    fn verify_transition(&self, label: &str, case: &setup_transition) -> Result<(), String> {
        use effect::*;
        with_profile(case.initial.as_deref(), |directory| {
            self.execute(directory, case.clock_ms, commit_mode::normal)?
                .verify(
                    label,
                    Ok(0),
                    &case.response,
                    &[read, clock, commit, staged, published, durable, console],
                )?;
            directory.verify_snapshot(Some(&case.committed))?;
            let identity = snapshot_identity::read(directory)?;
            self.execute(directory, case.clock_ms, commit_mode::normal)?
                .verify(
                    &format!("{label} repeat"),
                    Ok(0),
                    &case.response,
                    &[read, console],
                )?;
            directory.verify_snapshot(Some(&case.committed))?;
            ensure(
                snapshot_identity::read(directory)? == identity,
                format!("{label} repeat rewrote the persisted object"),
            )
        })
    }

    fn verify(&self) -> Result<(), String> {
        use effect::*;
        self.verify_ceiling_denials()?;
        self.verify_transition("first setup completion", &self.fixtures.first_run)?;
        self.verify_transition(
            "saved pending setup completion",
            &self.fixtures.saved_pending,
        )?;
        let clock_ms = self.fixtures.first_run.clock_ms;
        with_profile(Some(&self.fixtures.prior_state), |directory| {
            let identity = snapshot_identity::read(directory)?;
            self.execute(directory, clock_ms, commit_mode::normal)?
                .verify(
                    "already-complete setup",
                    Ok(0),
                    &self.fixtures.prior_response,
                    &[read, console],
                )?;
            directory.verify_snapshot(Some(&self.fixtures.prior_state))?;
            ensure(
                snapshot_identity::read(directory)? == identity,
                "already-complete state changed file identity",
            )
        })?;
        with_profile(Some(b"{"), |directory| {
            self.execute(directory, clock_ms, commit_mode::normal)?
                .verify("malformed setup", Ok(42), b"", &[read])?;
            directory.verify_snapshot(Some(b"{"))
        })?;
        with_profile(None, |directory| {
            self.execute(directory, clock_ms, commit_mode::refuse_before_rename)?
                .verify(
                    "pre-publication write refusal",
                    Ok(44),
                    b"",
                    &[read, clock, commit, staged],
                )?;
            directory.verify_snapshot(None)
        })?;
        with_profile(None, |directory| {
            self.execute(directory, clock_ms, commit_mode::uncertain_after_rename)?
                .verify(
                    "uncertain post-publication outcome",
                    Err(execution_error::setup_commit_unknown),
                    b"",
                    &[read, clock, commit, staged, published],
                )?;
            directory.verify_snapshot(Some(&self.fixtures.first_run.committed))
        })
    }
}

#[derive(PartialEq, Eq)]
struct snapshot_identity {
    modified: SystemTime,
    #[cfg(unix)]
    inode: u64,
}

impl snapshot_identity {
    fn read(directory: &scratch_directory) -> Result<Self, String> {
        let metadata = fs::symlink_metadata(directory.object())
            .map_err(|error| format!("inspect setup state before no-op qualification: {error}"))?;
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            modified: metadata
                .modified()
                .map_err(|error| format!("read setup state modification timestamp: {error}"))?,
            #[cfg(unix)]
            inode: metadata.ino(),
        })
    }
}

fn with_profile(
    initial: Option<&[u8]>,
    operation: impl FnOnce(&scratch_directory) -> Result<(), String>,
) -> Result<(), String> {
    let directory = scratch_directory::create()?;
    if let Some(bytes) = initial {
        write_private_bytes(&directory.object(), bytes)?;
    }
    directory.verify_snapshot(initial)?;
    let result = operation(&directory);
    let path = directory.0.clone();
    drop(directory);
    ensure(
        !path.exists(),
        "cannot retire the isolated setup completion scratch",
    )?;
    result
}

pub(super) fn run() -> Result<(), String> {
    thread::Builder::new()
        .name("setup-completion-proof".to_owned())
        .stack_size(12 * 1024 * 1024)
        .spawn(|| {
            let fixtures = fixtures::read()?;
            completion_proof::new(&fixtures)?.verify()?;
            println!("host setup completion matched Linux first-run and saved-pending responses and files, preserved completed state, and verified refused and uncertain commits");
            Ok(())
        })
        .map_err(|error| format!("start setup completion proof: {error}"))?
        .join()
        .map_err(|_| "setup completion proof panicked".to_owned())?
}
