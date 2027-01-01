//! ADR 0314. Boot the same catalog disk with separate, unmodified C clients.
//! The firmware descriptor never contains a mapping, symbol or import list.
use super::*;
use anomalous_macho_adapter::{
    darwin_discovery::{self, discovery_plan},
    darwin_link::symbol,
};

const limit: u64 = 3 * 4096;
const sizes: [&str; 2] = ["96M", "320M"];

pub(super) struct program {
    bytes: Vec<u8>,
    digest: String,
    catalog: [Vec<u8>; 2],
    process: Option<process::input>,
}
pub(super) struct observations {
    pub buffer: u64,
    pub write: String,
    pub exit: String,
    pub message: Vec<u8>,
    pub main_return: Option<u64>,
}

fn directory() -> Result<PathBuf, String> {
    Ok(repository_root()?.join("build/darwin-discovery"))
}

impl program {
    fn new(bytes: Vec<u8>, process: Option<process::input>) -> Result<Self, String> {
        let catalog = darwin_runtime_artifact::catalog(&directory()?)?;
        let digest = darwin_process::sha256(&bytes)?;
        Ok(Self {
            bytes,
            digest,
            catalog,
            process,
        })
    }

    // Reverse the guest's order to check catalog identity independently.
    fn resolve(&self, seed: u64) -> Result<discovery_plan, String> {
        let [library, reply] = &self.catalog;
        let catalog: [&[u8]; 2] = if seed.is_multiple_of(64) {
            [library, reply]
        } else {
            [reply, library]
        };
        let plan = darwin_discovery::resolve(&self.bytes, catalog, seed)
            .map_err(|e| format!("Darwin discovery admission failed: {e:?}"))?;
        let pages = [
            1 + seed % 167,
            171 + 3 * (seed % 163) % 163,
            341 + 5 * (seed % 157) % 157,
        ];
        if plan.images.map(|p| p.base) != pages.map(|n| 0x1_0000_0000 + 4096 * n) {
            return Err("unexpected Darwin discovery placements".into());
        }
        Ok(plan)
    }

    fn message(&self, plan: &discovery_plan) -> Result<(u64, Vec<u8>), String> {
        let app = plan.images[0];
        let span = app.constant.ok_or("missing Darwin client constant")?;
        let range = (span.start - app.base) as usize..(span.end - app.base) as usize;
        let message = self
            .bytes
            .get(range)
            .and_then(|s| s.strip_suffix(&[0]))
            .ok_or("expected Darwin output followed by NUL")?;
        let bounds = if plan.main_return(&self.bytes).is_some() {
            1..=max_output
        } else if self.process.is_some() {
            return Err("Darwin process input requires a returning main".into());
        } else {
            10..=10
        };
        if !bounds.contains(&message.len()) {
            return Err("Darwin output length does not match the startup contract".into());
        }
        Ok((span.start, message.to_vec()))
    }

    pub(super) fn process_records(&self) -> usize {
        usize::from(self.process.is_some())
    }

    pub(super) fn attach(
        &self,
        command: &mut Command,
    ) -> Result<Option<process::snapshot>, String> {
        // Snapshot the bounded inputs before QEMU starts. Never pass a
        // caller's path, which may have changed during the build.
        command.arg("-snapshot");
        let info = descriptor(self.bytes.len(), &self.digest)?;
        for (name, data) in [("info", &info), ("client", &self.bytes)] {
            let path = directory()?.join(format!("{}.{name}", self.digest));
            remove_optional_file(&path)?;
            fs::File::create_new(&path)
                .and_then(|mut f| f.write_all(data))
                .map_err(|e| format!("snapshot Darwin {name}: {e}"))?;
            attach_file(command, name, &path)?;
        }
        self.process
            .as_ref()
            .map(|input| {
                let snapshot = input.snapshot(&directory()?)?;
                attach_file(command, "process", &snapshot.0)?;
                Ok(snapshot)
            })
            .transpose()
    }

    pub(super) fn check(&self, records: &[structured_record]) -> Result<observations, String> {
        let found = &records[9];
        let event = "kernel.darwin_application_test.discovered";
        require_control_header(
            found,
            event,
            &[
                "seed",
                "client_base",
                "library_base",
                "reply_base",
                "direct",
                "imports",
                "sha256",
            ],
        )?;
        if required_string(found, event, "sha256")? != self.digest {
            return Err("Darwin discovery client digest mismatch".into());
        }
        let free = required_number(&records[4], "kernel.memory.ready", "free_frames")?;
        let seed = free.div_ceil(2048) * 8;
        require_number(found, event, "seed", seed)?;
        let plan = self.resolve(seed)?;
        let [app, calls, reply] = plan.images;
        let address = |record: &structured_record, event: &str, key: &str, value: u64| {
            require_string(record, event, key, &format!("{value:#x}"))
        };
        for (key, base) in [
            ("client_base", app.base),
            ("library_base", calls.base),
            ("reply_base", reply.base),
        ] {
            address(found, event, key, base)?;
        }
        require_number(found, event, "direct", plan.direct_count as u64)?;
        require_number(found, event, "imports", plan.client().len() as u64)?;
        let ready = &records[8];
        let event = "kernel.darwin_application_test.ready";
        require_control_header(
            ready,
            event,
            &["entry", "stack", "image_bytes", "reserved_bytes"],
        )?;
        address(ready, event, "entry", plan.entry)?;
        require_string(ready, event, "stack", "0x7ffefff00000")?;
        require_number(ready, event, "image_bytes", self.bytes.len() as u64)?;
        require_number(ready, event, "reserved_bytes", 1 << 32)?;

        // These offsets come from the separately pinned, unchanged runtime
        // files. A resolver error in either direction must also fail replay.
        let bound = &records[10];
        let event = "kernel.darwin_application_test.bound";
        let mut keys = vec!["library_base", "library_bytes", "got", "__exit", "_write"];
        if plan.client().len() == 3 {
            keys.push("___error");
        }
        require_control_header(bound, event, &keys)?;
        address(bound, event, "library_base", calls.base)?;
        require_number(bound, event, "library_bytes", self.catalog[0].len() as u64)?;
        address(bound, event, "got", app.base + 4096)?;
        for (i, binding) in plan.client().iter().enumerate() {
            let (name, target) = match binding.symbol {
                symbol::write => ("_write", calls.base + 0x378),
                symbol::error => ("___error", reply.base + 0x340),
                symbol::exit => ("__exit", calls.base + 0x3a7),
            };
            if binding.target != target || binding.slot != app.base + 4096 + 8 * i as u64 {
                return Err("unexpected Darwin discovery binding".into());
            }
            address(bound, event, name, target)?;
        }
        let initialized = &records[11];
        let event = "kernel.darwin_application_test.initialized";
        require_control_header(
            initialized,
            event,
            &[
                "reply_base",
                "reply_bytes",
                "ny_target",
                "rebase_slot",
                "rebase_target",
                "first_init",
                "second_init",
                "marker",
            ],
        )?;
        require_number(
            initialized,
            event,
            "reply_bytes",
            self.catalog[1].len() as u64,
        )?;
        for (key, value) in [
            ("reply_base", reply.base),
            ("ny_target", reply.base + 0x350),
            ("rebase_slot", reply.base + 4096),
            ("rebase_target", reply.base + 0x3b0),
            ("first_init", reply.base + 0x386),
            ("second_init", calls.base + 0x3bf),
            ("marker", 0x626f_756e_6400_0002),
        ] {
            address(initialized, event, key, value)?;
        }
        let (buffer, message) = self.message(&plan)?;
        process::check(self.process.as_ref(), &records[12])?;
        Ok(observations {
            buffer,
            write: format!("{:#x}", calls.base + 0x38d),
            exit: format!("{:#x}", calls.base + 0x3bd),
            message,
            main_return: plan.main_return(&self.bytes),
        })
    }
}

pub(super) fn descriptor(len: usize, digest: &str) -> Result<Vec<u8>, String> {
    let mut info = (len as u64).to_le_bytes().to_vec();
    if digest.len() != 64 || !digest.is_ascii() {
        return Err("invalid Darwin SHA-256".into());
    }
    for i in (0..64).step_by(2) {
        info.push(u8::from_str_radix(&digest[i..i + 2], 16).map_err(|_| "invalid Darwin SHA-256")?);
    }
    Ok(info)
}

fn attach_file(command: &mut Command, name: &str, path: &Path) -> Result<(), String> {
    let file = path
        .to_str()
        .ok_or("non-UTF8 Darwin snapshot path")?
        .replace(',', ",,");
    command
        .arg("-fw_cfg")
        .arg(format!("name=opt/anomalous-darwin-{name},file={file}"));
    Ok(())
}

pub(crate) fn replay(path: &Path, log: &Path) -> Result<(), String> {
    replay_with(path, None, log)
}

pub(crate) fn replay_process(path: &Path, input: &Path, log: &Path) -> Result<(), String> {
    replay_with(path, Some(process::input::read(input)?), log)
}

fn replay_with(path: &Path, process: Option<process::input>, log: &Path) -> Result<(), String> {
    let program = program::new(linux_process::read_bounded(path, limit)?, process)?;
    let bytes = linux_process::read_bounded(log, transcript_limit as u64)?;
    let transcript = std::str::from_utf8(&bytes).map_err(|_| "invalid UTF-8 in Darwin log")?;
    verify_evidence(
        profile::discovery,
        transcript,
        Some(&program),
        boot::source::replay,
    )
    .map(|_| ())
}

fn logs(label: &str) -> Result<[PathBuf; 2], String> {
    let root = repository_root()?.join("build");
    let paths = sizes.map(|size| root.join(format!("qemu_darwin_discovery_{label}_{size}.log")));
    for path in &paths {
        remove_optional_file(path)?;
    }
    Ok(paths)
}

fn execute(
    boot: &built_image,
    paths: &[PathBuf; 2],
    bytes: Vec<u8>,
    process: Option<process::input>,
) -> Result<(), String> {
    let client = program::new(bytes, process)?;
    let disk = fs::read(&boot.path).map_err(|e| format!("read Darwin discovery image: {e}"))?;
    client.message(&client.resolve(96)?)?;
    if count_subslice(&disk, &client.bytes) != 0
        || client
            .catalog
            .iter()
            .any(|library| count_subslice(&disk, library) != 1)
    {
        return Err(
            "expected a Darwin catalog disk with one copy per library and no client".into(),
        );
    }
    run_pair(profile::discovery, &boot.path, sizes, paths, Some(&client))
}

pub(crate) fn smoke() -> Result<(), String> {
    let direct = logs("direct")?;
    let transitive = logs("transitive")?;
    build_and_inspect_normal_image()?;
    let boot = build(profile::discovery)?;
    let root = repository_root()?;
    let original = darwin_runtime_artifact::linked(&root, &root.join("build"), profile::startup)?;
    let second = linux_process::read_bounded(&directory()?.join("consumer.macho"), limit)?;
    execute(&boot, &direct, original.client, None)?;
    execute(&boot, &transitive, second, None)?;
    let first_path = root.join("build/darwin-startup/consumer.macho");
    let second_path = directory()?.join("consumer.macho");
    for (other, logs) in [(&first_path, &transitive), (&second_path, &direct)] {
        for log in logs {
            if replay(other, log).err().as_deref()
                != Some("Darwin discovery client digest mismatch")
            {
                return Err(
                    "Darwin discovery replay did not identify the substituted client".into(),
                );
            }
        }
    }
    println!("Verified two external Darwin programs on the same catalog disk");
    Ok(())
}

pub(crate) fn run(path: &Path) -> Result<(), String> {
    run_with(path, None)
}

pub(crate) fn run_process(path: &Path, input: &Path) -> Result<(), String> {
    run_with(path, Some(input))
}

fn run_with(path: &Path, input: Option<&Path>) -> Result<(), String> {
    let client = linux_process::read_bounded(path, limit)?;
    let paths = logs("external")?;
    let process = input.map(process::input::read).transpose()?;
    let boot = build(profile::discovery)?;
    execute(&boot, &paths, client, process)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn darwin_discovery_descriptor_holds_only_length_and_raw_digest() {
        let info = descriptor(8520, &"00f5".repeat(16)).unwrap();
        assert_eq!(info.len(), 40);
        assert_eq!(info[..8], 8520_u64.to_le_bytes());
        assert_eq!(info[8..], [0, 0xf5].repeat(16));
        for bad in ["aa".repeat(31), "az".repeat(32), "å".repeat(32)] {
            assert!(descriptor(8520, &bad).is_err());
        }
    }
}
