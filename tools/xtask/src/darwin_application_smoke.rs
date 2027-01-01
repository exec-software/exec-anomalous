//! Package the raw or runtime-linked Mach-O alongside the Ny veil. All
//! profiles share the boot and ELF checks, with distinct transcript contracts.
use super::*;
mod boot;
pub(super) mod discovery;
mod process;
pub(super) const discovery_feature: &str = "darwin_discovery_test";

pub(super) const feature: &str = "darwin_application_test";
pub(super) const runtime_feature: &str = "darwin_runtime_test";
pub(super) const dynamic_feature: &str = "darwin_dynamic_test";
pub(super) const startup_feature: &str = "darwin_startup_test";
const reply_symbol: &str = "anomalous_darwin_reply";
const library_symbol: &str = "anomalous_darwin_library";
pub(super) const c_feature: &str = "darwin_c_test";
const payload: &str = "anomalous_darwin_fixture";
const transcript_limit: usize = 16 * 1024;
const max_main_writes: usize = 8;
const max_output: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum profile {
    application,
    runtime,
    c,
    dynamic,
    startup,
    discovery,
}

const profiles: [profile; 6] = [
    profile::application,
    profile::runtime,
    profile::c,
    profile::dynamic,
    profile::startup,
    profile::discovery,
];

impl profile {
    fn linked(self) -> bool {
        matches!(self, Self::dynamic | Self::startup | Self::discovery)
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::application => "application",
            Self::runtime => "runtime",
            Self::c => "c",
            Self::dynamic => "dynamic",
            Self::startup => "startup",
            Self::discovery => "discovery",
        }
    }

    fn features(self) -> &'static [&'static str] {
        match self {
            Self::application => &[feature],
            Self::runtime => &[feature, runtime_feature],
            Self::c => &[feature, runtime_feature, c_feature],
            Self::dynamic => &[feature, runtime_feature, c_feature, dynamic_feature],
            Self::discovery => &[
                feature,
                runtime_feature,
                c_feature,
                dynamic_feature,
                startup_feature,
                discovery_feature,
            ],
            Self::startup => &[
                feature,
                runtime_feature,
                c_feature,
                dynamic_feature,
                startup_feature,
            ],
        }
    }

    fn image_bytes(self) -> usize {
        match self {
            Self::application => 446,
            Self::runtime => 768,
            Self::c => 1025,
            Self::dynamic | Self::startup => 8568,
            Self::discovery => unreachable!("external client has no fixed size"),
        }
    }

    fn entry(self) -> u64 {
        match self {
            Self::application | Self::runtime => 0x1_0000_0168,
            Self::c => 0x1_0000_02b0,
            Self::dynamic => 0x1_0000_03c0,
            Self::startup => 0x1_0000_03f8,
            Self::discovery => unreachable!("external client has no fixed entry"),
        }
    }
}

pub(super) fn selected(features: &[&str]) -> Option<profile> {
    // Only a standalone profile may supply a Darwin payload.
    profiles
        .into_iter()
        .find(|kind| features == kind.features())
}

pub(super) struct packaged_image {
    pub(super) object: PathBuf,
    pub(super) kind: profile,
    image: Vec<u8>,
    libraries: Vec<(&'static str, Vec<u8>)>,
}

pub(super) fn package_image(
    root: &Path,
    build: &Path,
    kind: profile,
) -> Result<packaged_image, String> {
    let directory = build.join(format!("darwin-{}", kind.name()));
    fs::create_dir_all(&directory).map_err(|e| format!("create Darwin directory: {e}"))?;
    let object = directory.join("fixture.o");
    remove_optional_file(&object)?;
    let mut libraries = Vec::new();
    let image = match kind {
        profile::application => darwin_process::fixture(),
        profile::runtime => darwin_runtime_artifact::fixture(root, build)?,
        profile::c => darwin_runtime_artifact::c_fixture(root, build)?,
        profile::dynamic | profile::startup | profile::discovery => {
            let files = darwin_runtime_artifact::linked(root, build, kind)?;
            libraries.push((library_symbol, files.library));
            if let Some(reply) = files.reply {
                libraries.push((reply_symbol, reply));
            }
            files.client
        }
    };
    if !kind.linked() {
        anomalous_macho_adapter::inspect(&image)
            .map_err(|e| format!("self-built Mach-O fixture rejected: {e:?}"))?;
        // Match the fixed-width extern static in the kernel. The path accepted by
        // the inert inspector never feeds this build.
        if image.len() != kind.image_bytes()
            || !image.starts_with(&darwin_process::image_header(
                kind.image_bytes(),
                kind.entry(),
            ))
        {
            return Err(
                "Darwin size, entry or load commands differ from the selected profile".into(),
            );
        }
        fs::write(directory.join("fixture.macho"), &image)
            .map_err(|e| format!("write Darwin image: {e}"))?;
    }
    // Preserve each file intact. Only the guest resolves pointers.
    let client_file = if kind.linked() {
        "consumer.macho"
    } else {
        "fixture.macho"
    };
    let mut library_wrapper = String::new();
    for (symbol, _) in &libraries {
        let name = match *symbol {
            library_symbol => darwin_runtime_artifact::dylib,
            reply_symbol => darwin_runtime_artifact::reply_dylib,
            _ => return Err("unknown Darwin library".into()),
        };
        library_wrapper.push_str(&format!(
            r#".balign 16
.global {symbol}
.type {symbol},@object
{symbol}:
.incbin "{name}"
.size {symbol},.-{symbol}
"#
        ));
    }
    let client_wrapper = if kind == profile::discovery {
        String::new()
    } else {
        format!(
            r#".balign 16
.global {payload}
.type {payload},@object
{payload}:
.incbin "{client_file}"
.size {payload},.-{payload}
"#
        )
    };
    fs::write(
        directory.join("fixture.S"),
        format!(
            r#".section .rodata.darwin_application,"a",@progbits
{client_wrapper}{library_wrapper}.section .note.GNU-stack,"",@progbits
"#
        ),
    )
    .map_err(|e| format!("write Darwin fixture wrapper: {e}"))?;
    run_checked(
        &directory,
        "as",
        ["--64", "--fatal-warnings", "-o", "fixture.o", "fixture.S"].map(OsString::from),
    )?;
    Ok(packaged_image {
        object,
        kind,
        image,
        libraries,
    })
}

pub(super) fn inspect_linked(
    root: &Path,
    kernel: &Path,
    artifact: &packaged_image,
) -> Result<(), String> {
    let bytes = fs::read(kernel).map_err(|e| format!("read linked Darwin kernel: {e}"))?;
    let elf = parse_elf64(&bytes)?;
    let symbols = native_application_artifact::listing(root, kernel)?;
    // Compare with the bytes retained in memory before assembly and linking.
    let veil = fs::read(root.join("build/darwin-veil/veil.bin"))
        .map_err(|e| format!("read retained Darwin veil: {e}"))?;
    let veil_symbols =
        native_application_artifact::listing(root, &root.join("build/darwin-veil/veil.elf"))?;
    let sites = darwin_veil_artifact::gate_sites(&veil, &veil_symbols)?;
    let info: Vec<u8> = std::iter::once(veil.len() as u64)
        .chain(sites)
        .flat_map(u64::to_le_bytes)
        .collect();
    let mut inputs = vec![
        ("anomalous_darwin_veil", &veil, 16),
        ("anomalous_darwin_veil_info", &info, 8),
    ];
    if artifact.kind == profile::discovery {
        if symbols.contains(payload) || count_subslice(&bytes, &artifact.image) != 0 {
            return Err("discovery kernel contains a built-in client".into());
        }
    } else {
        inputs.push((payload, &artifact.image, 16));
    }
    for (symbol, library) in &artifact.libraries {
        inputs.push((*symbol, library, 16));
    }
    for (name, source, alignment) in inputs {
        if symbol_kind_from_listing(&symbols, name)? != 'R' {
            return Err(format!("{name} must be a read-only symbol"));
        }
        let start = symbol_u64_from_listing(&symbols, name)?;
        if !start.is_multiple_of(alignment) {
            return Err(format!("{name} is not {alignment}-byte aligned"));
        }
        native_application_artifact::inspect_readonly_payload(
            &bytes, &elf, &symbols, start, source,
        )
        .map_err(|e| format!("{name}: {e}"))?;
    }
    let entry = symbol_u64_from_listing(&symbols, "x86_64_linux_syscall_entry")?;
    let trusted = symbol_u64_from_listing(&symbols, "x86_64_linux_syscall_trusted_stack")?;
    let load = elf
        .program_headers
        .iter()
        .copied()
        .find(|h| h.kind == 1 && h.flags == 5 && elf_virtual_bytes(&bytes, *h, entry, 14).is_ok())
        .ok_or("Darwin SYSCALL entry is not executable")?;
    let prefix = elf_virtual_bytes(&bytes, load, entry, 14)?;
    check_stack_switch(
        prefix,
        entry,
        trusted,
        symbol_u64_from_listing(&symbols, "x86_64_linux_syscall_user_stack")?,
        symbol_u64_from_listing(&symbols, "x86_64_linux_syscall_stack_top")?,
    )?;

    let listing = run_output_checked(
        root,
        "objdump",
        [
            "--disassemble=x86_64_linux_syscall_entry".into(),
            "--no-show-raw-insn".into(),
            kernel.as_os_str().to_owned(),
        ],
    )?;
    let text = std::str::from_utf8(&listing).map_err(|_| "invalid syscall disassembly")?;
    check_dispatch(text)?;
    fs::write(
        artifact.object.with_file_name("syscall.disassembly"),
        listing,
    )
    .map_err(|e| format!("retain Darwin SYSCALL disassembly: {e}"))
}

// SYSCALL leaves RSP untrusted. Check both RIP-relative MOVs, including the
// linked destinations. No other instruction may precede the stack switch.
fn check_stack_switch(
    prefix: &[u8],
    entry: u64,
    trusted: u64,
    user: u64,
    top: u64,
) -> Result<(), String> {
    if entry.checked_add(14) != Some(trusted) || prefix.len() != 14 || user == top {
        return Err("Darwin SYSCALL stack switch extent or scratch storage changed".into());
    }
    for (offset, opcode, next, target) in [(0, 0x89, trusted - 7, user), (7, 0x8b, trusted, top)] {
        let instruction = &prefix[offset..offset + 7];
        let disp = i32::from_le_bytes(instruction[3..].try_into().unwrap());
        if instruction[..3] != [0x48, opcode, 0x25]
            || next.checked_add_signed(i64::from(disp)) != Some(target)
        {
            return Err("Darwin SYSCALL did not save user RSP and select the trusted stack".into());
        }
    }
    Ok(())
}

fn check_dispatch(text: &str) -> Result<(), String> {
    let mut dispatched = false;
    let mut returned = false;
    for line in text.lines() {
        let Some((address, body)) = line.split_once(':') else {
            continue;
        };
        if u64::from_str_radix(address.trim(), 16).is_err() {
            continue;
        }
        match body.split_whitespace().next() {
            Some("call" | "callq")
                if !dispatched && body.ends_with("<x86_64_linux_syscall_dispatch>") =>
            {
                dispatched = true
            }
            Some("iretq") if dispatched && !returned => returned = true,
            Some("call" | "callq" | "iretq" | "sysret" | "sysretq" | "swapgs") => {
                return Err("unexpected Darwin SYSCALL transfer".into());
            }
            _ => {}
        }
    }
    if !returned {
        return Err("Darwin SYSCALL entry lacks a dispatch followed by IRETQ".into());
    }
    Ok(())
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    for marker in [
        payload,
        "darwin_application",
        "darwin_runtime",
        "darwin_c_test",
        "darwin_c_fixture",
        "darwin_dynamic",
        "darwin_startup",
        "darwin_discovery",
        "opt/anomalous-darwin-",
        reply_symbol,
        "@rpath/libanomalous_reply.dylib",
        library_symbol,
        "@rpath/libanomalous_darwin.dylib",
        "anomalous_macho_adapter",
        "darwin_veil",
    ] {
        if symbols.contains(marker) || count_subslice(bytes, marker.as_bytes()) != 0 {
            return Err(format!(
                "normal kernel retains Darwin proof marker {marker}"
            ));
        }
    }
    // Each profile has a fixed header, including __TEXT.filesize. Looking
    // for it also catches an unnamed copy without building a guest runtime.
    if profiles
        .into_iter()
        .filter(|kind| !kind.linked())
        .any(|kind| {
            count_subslice(
                bytes,
                &darwin_process::image_header(kind.image_bytes(), kind.entry()),
            ) != 0
        })
    {
        return Err("normal kernel contains the Mach-O guest fixture".into());
    }
    Ok(())
}

pub(super) fn build(kind: profile) -> Result<built_image, String> {
    let image = build_image_with_context(kind.features(), None)?;
    println!(
        "Darwin {} image inspected: {}",
        kind.name(),
        image.path.display()
    );
    Ok(image)
}

pub(super) fn smoke(kind: profile) -> Result<(), String> {
    let directory = repository_root()?.join("build");
    let sizes = ["96M", "320M"];
    let logs = sizes.map(|size| directory.join(format!("qemu_darwin_{}_{size}.log", kind.name())));
    for log in &logs {
        remove_optional_file(log)?;
    }
    build_and_inspect_normal_image()?;
    let image = self::build(kind)?;
    run_pair(kind, &image.path, sizes, &logs, None)
}

fn run_pair(
    kind: profile,
    image: &Path,
    sizes: [&str; 2],
    logs: &[PathBuf; 2],
    program: Option<&discovery::program>,
) -> Result<(), String> {
    let (small, first) = run_size(kind, image, sizes[0], program)?;
    let (large, second) = run_size(kind, image, sizes[1], program)?;
    // Each verified boot already requires free + unavailable == total and
    // free frames * frame size == the supplied usable memory.
    if large.free_frames.checked_sub(small.free_frames)
        != Some((320 - 96) * 1024 * 1024 / memory_frame_size)
    {
        return Err("Darwin boots lack the exact 224 MiB free-frame delta".into());
    }
    if small.stdout != large.stdout
        || small.write_lengths != large.write_lengths
        || small.returning_main != large.returning_main
    {
        return Err("Darwin boots disagree about the caller or output".into());
    }
    for (path, transcript) in logs.iter().zip([first, second]) {
        if let Err(error) = fs::write(path, transcript) {
            for log in logs {
                remove_optional_file(log)?;
            }
            return Err(format!("retain {}: {error}", path.display()));
        }
    }
    if small
        .stdout
        .strip_suffix(b"\n")
        .is_some_and(|line| line.iter().all(|b| matches!(b, 0x20..=0x7e)))
    {
        std::io::stdout()
            .lock()
            .write_all(&small.stdout)
            .map_err(|e| format!("display verified Darwin stdout: {e}"))?;
    } else {
        println!("Darwin stdout bytes {:02x?}", small.stdout);
    }
    let check = match kind {
        profile::discovery if small.returning_main => {
            "C11 main returned through the startup shim with errno 0"
        }
        profile::discovery => {
            "external C11 consumer initialized the discovered catalog and checked errno 9"
        }
        profile::application => "x86-64 checked EBADF",
        profile::runtime => "runtime checked errno 9",
        profile::c => "C11 consumer checked errno 9",
        profile::dynamic => "C11 consumer bound three dylib imports, checked errno 9",
        profile::startup => {
            "C11 consumer initialized two dylibs, checked four binds, one rebase and errno 9"
        }
    };
    println!(
        "Darwin {check}, wrote {} bytes and exited with status 0 at 96M and 320M",
        small.stdout.len()
    );
    Ok(())
}

struct run_evidence {
    free_frames: u64,
    stdout: Vec<u8>,
    write_lengths: Vec<usize>,
    returning_main: bool,
}

fn run_size(
    kind: profile,
    image: &Path,
    size: &str,
    program: Option<&discovery::program>,
) -> Result<(run_evidence, String), String> {
    let mut command = qemu_command_with_memory(image, size)?;
    command.args([
        "-cpu",
        "Nehalem",
        "-nic",
        "none",
        "-display",
        "none",
        "-monitor",
        "none",
        "-device",
        "isa-debug-exit,iobase=0xf4,iosize=0x04",
    ]);
    // Keep the private launch file only while QEMU may still need it.
    let _snapshot = program
        .map(|client| client.attach(&mut command))
        .transpose()?;
    println!("Darwin {} QEMU RAM: {size}", kind.name());
    let mut evidence = None;
    run_qemu_with_transcript(command, smoke_timeout, |status, transcript| {
        if status.code() != Some(qemu_success_status) {
            return Err(format!(
                "Darwin guest did not report success at {size}: {status}"
            ));
        }
        evidence = Some((
            verify_evidence(kind, transcript, program, boot::source::live)?,
            transcript.to_owned(),
        ));
        Ok(())
    })?;
    evidence.ok_or_else(|| format!("missing Darwin evidence at {size}"))
}

pub(super) fn replay(kind: profile, path: &Path) -> Result<(), String> {
    let bytes = linux_process::read_bounded(path, transcript_limit as u64)?;
    let transcript = std::str::from_utf8(&bytes).map_err(|_| "invalid UTF-8 in Darwin log")?;
    verify_records(kind, transcript).map(|_| ())
}

fn verify_records(kind: profile, transcript: &str) -> Result<run_evidence, String> {
    verify_evidence(kind, transcript, None, boot::source::replay)
}

fn verify_evidence(
    kind: profile,
    transcript: &str,
    program: Option<&discovery::program>,
    source: boot::source,
) -> Result<run_evidence, String> {
    if transcript.len() > transcript_limit {
        return Err("Darwin transcript exceeds 16 KiB".into());
    }
    let process_records = program.map_or(0, discovery::program::process_records);
    let legacy_count = match kind {
        profile::application => 14,
        profile::runtime | profile::c => 15,
        profile::dynamic => 16,
        profile::startup => 17,
        profile::discovery => 18 + process_records,
    };
    // One held/write pair is already included in the base lifecycle.
    let extra = if kind == profile::discovery {
        2 * (max_main_writes - 1)
    } else {
        0
    };
    let max_records = legacy_count + boot::network_records + extra;
    let mut records = Vec::with_capacity(max_records);
    for line in transcript.lines() {
        if line.is_empty()
            || line.trim() != line
            || line.len() > 4096
            || records.len() == max_records
        {
            return Err("empty, padded, extra or oversized Darwin record".into());
        }
        records.push(json_parser::new(line).parse_record()?);
    }
    let current_boot = boot::verify(&mut records, legacy_count, source)?;

    // These are fixed expectations from the reviewed image, independent of
    // what the kernel decodes. Each resume address immediately follows a
    // SYSCALL. Library callers reuse the same write wrapper.
    let discovered;
    let (buffer, refused_rip, write_rip, exit_rip, expected, calls, main_return) = if kind
        == profile::discovery
    {
        discovered = program
            .ok_or("missing Darwin discovery client")?
            .check(&records)?;
        (
            discovered.buffer,
            discovered.write.as_str(),
            discovered.write.as_str(),
            discovered.exit.as_str(),
            discovered.message.as_slice(),
            &records[12 + process_records..],
            discovered.main_return,
        )
    } else {
        let (buffer, refused_rip, write_rip, exit_rip) = match kind {
            profile::discovery => unreachable!(),
            profile::application => (0x1_0000_01b4, "0x100000181", "0x10000019c", "0x1000001b2"),
            profile::runtime => (0x1_0000_0230, "0x100000255", "0x100000255", "0x100000286"),
            profile::c => (0x1_0000_03f6, "0x100000374", "0x100000374", "0x1000003a4"),
            profile::startup => (0x1_0000_04de, "0x10000338d", "0x10000338d", "0x1000033bd"),
            profile::dynamic => (0x1_0000_0482, "0x100003225", "0x100003225", "0x100003255"),
        };
        let ready = &records[8];
        let event = "kernel.darwin_application_test.ready";
        require_control_header(
            ready,
            event,
            &["entry", "stack", "image_bytes", "reserved_bytes"],
        )?;
        require_string(ready, event, "entry", &format!("{:#x}", kind.entry()))?;
        require_string(ready, event, "stack", "0x7ffefff00000")?;
        require_number(ready, event, "image_bytes", kind.image_bytes() as u64)?;
        require_number(ready, event, "reserved_bytes", 1 << 32)?;

        if kind.linked() {
            let record = &records[9];
            let event = "kernel.darwin_application_test.bound";
            require_control_header(
                record,
                event,
                &[
                    "library_base",
                    "library_bytes",
                    "got",
                    "__exit",
                    "___error",
                    "_write",
                ],
            )?;
            let (size, exit, error, write) = if kind == profile::startup {
                (8632, "0x1000033a7", "0x100006340", "0x100003378")
            } else {
                (4424, "0x10000323f", "0x100003257", "0x100003210")
            };
            require_number(record, event, "library_bytes", size)?;
            for (key, expected) in [
                ("library_base", "0x100003000"),
                ("got", "0x100001000"),
                ("__exit", exit),
                ("___error", error),
                ("_write", write),
            ] {
                require_string(record, event, key, expected)?;
            }
        }
        if kind == profile::startup {
            let record = &records[10];
            let event = "kernel.darwin_application_test.initialized";
            require_control_header(
                record,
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
            require_number(record, event, "reply_bytes", 8584)?;
            for (key, expected) in [
                ("reply_base", "0x100006000"),
                ("ny_target", "0x100006350"),
                ("rebase_slot", "0x100007000"),
                ("rebase_target", "0x1000063b0"),
                ("first_init", "0x100006386"),
                ("second_init", "0x1000033bf"),
                ("marker", "0x626f756e64000002"),
            ] {
                require_string(record, event, key, expected)?;
            }
        }
        let calls =
            &records[9 + usize::from(kind.linked()) + usize::from(kind == profile::startup)..];
        (
            buffer,
            refused_rip,
            write_rip,
            exit_rip,
            b"anomalous\n".as_slice(),
            calls,
            None,
        )
    };
    let count = expected.len() as u64;
    let returning_main = main_return.is_some();
    // Select the lifecycle from the independent executable bytes. A missing
    // refusal in an older client can never select the returning path.
    let (writes, terminal) = if let Some(exit_pc) = main_return {
        if !current_boot {
            return Err("returning Darwin main requires current boot evidence".into());
        }
        let (pairs, last) = calls
            .split_last_chunk::<4>()
            .ok_or("missing Darwin main return")?;
        verify_main_return(&last[0], exit_pc)?;
        (pairs, &last[1..])
    } else {
        if records.len() != legacy_count {
            return Err("extra records in Darwin refusal and retry lifecycle".into());
        }
        // An error preserves the caller's RDX (count). Only the successful
        // write returns a secondary result, which the caller expects to be zero.
        let refused = &calls[0];
        let event = "kernel.darwin_application_test.refused";
        require_control_header(
            refused,
            event,
            &[
                "selector",
                "fd",
                "buffer",
                "count",
                "return_rip",
                "value",
                "rdx",
                "carry",
                "bytes_accepted",
            ],
        )?;
        require_string(refused, event, "selector", "0x2000004")?;
        require_string(refused, event, "buffer", &format!("{buffer:#x}"))?;
        require_string(refused, event, "return_rip", refused_rip)?;
        for (name, value) in [
            ("fd", u64::from(u32::MAX)),
            ("count", count),
            ("value", 9),
            ("rdx", count),
            ("carry", 1),
            ("bytes_accepted", 0),
        ] {
            require_number(refused, event, name, value)?;
        }

        (&calls[1..3], &calls[3..])
    };
    let (stdout, write_lengths) = verify_writes(writes, buffer, expected, write_rip)?;
    let exit = &terminal[0];
    let event = "kernel.darwin_application_test.exit";
    require_control_header(exit, event, &["selector", "status", "return_rip"])?;
    require_string(exit, event, "selector", "0x2000001")?;
    require_number(exit, event, "status", 0)?;
    require_string(exit, event, "return_rip", exit_rip)?;

    if kind != profile::application {
        let runtime = &terminal[1];
        let event = "kernel.darwin_application_test.runtime";
        let mut fields = vec!["errno_address", "errno_before", "errno_after_success"];
        if !returning_main {
            fields.push("errno_after_error");
        }
        if kind != profile::discovery {
            fields.extend(["failure_result", "success_result"]);
        }
        if kind == profile::c || kind.linked() {
            fields.push("caller");
        }
        require_control_header(runtime, event, &fields)?;
        if kind == profile::c || kind.linked() {
            require_string(
                runtime,
                event,
                "caller",
                if returning_main {
                    "c11-main"
                } else if kind == profile::discovery {
                    "c11-discovery"
                } else if kind == profile::startup {
                    "c11-startup"
                } else if kind == profile::dynamic {
                    "c11-dynamic"
                } else {
                    "c11"
                },
            )?;
        }
        require_string(runtime, event, "errno_address", "0x7ffeffeffff0")?;
        require_number(runtime, event, "errno_before", 0)?;
        if !returning_main {
            require_number(runtime, event, "errno_after_error", 9)?;
        }
        require_number(
            runtime,
            event,
            "errno_after_success",
            if returning_main { 0 } else { 9 },
        )?;
        if kind != profile::discovery {
            require_string(runtime, event, "failure_result", "0xffffffffffffffff")?;
            require_number(runtime, event, "success_result", 10)?;
        }
    }

    let replies = write_lengths.len() as u64 + u64::from(!returning_main);
    verify_passed(&records[records.len() - 1], replies)?;
    Ok(run_evidence {
        free_frames: required_number(&records[4], "kernel.memory.ready", "free_frames")?,
        stdout,
        write_lengths,
        returning_main,
    })
}

fn verify_passed(passed: &structured_record, replies: u64) -> Result<(), String> {
    let event = "kernel.darwin_application_test.passed";
    require_control_header(
        passed,
        event,
        &["traps", "replies", "exits", "resources_restored"],
    )?;
    for (name, value) in [
        ("traps", replies + 1),
        ("replies", replies),
        ("exits", 1),
        ("resources_restored", 1),
    ] {
        require_number(passed, event, name, value)?;
    }
    Ok(())
}

/// Establish the next address from verified bytes. A new pass through
/// the constant can begin only at its end, never inside one write.
fn verify_writes(
    records: &[structured_record],
    buffer: u64,
    message: &[u8],
    write_rip: &str,
) -> Result<(Vec<u8>, Vec<usize>), String> {
    let (pairs, remainder) = records.as_chunks::<2>();
    if !remainder.is_empty()
        || !(1..=max_main_writes).contains(&pairs.len())
        || !(1..=max_output).contains(&message.len())
    {
        return Err("invalid Darwin write sequence".into());
    }
    let mut stdout = Vec::with_capacity(max_output);
    let mut lengths = Vec::with_capacity(pairs.len());
    for [held, write] in pairs {
        let count = required_number(held, "kernel.darwin_application_test.held", "count")?;
        let offset = stdout.len() % message.len();
        let remaining = (message.len() - offset).min(max_output - stdout.len());
        if !(1..=remaining as u64).contains(&count) {
            return Err("Darwin write exceeds payload or output bounds".into());
        }
        let address = buffer
            .checked_add(offset as u64)
            .ok_or("Darwin write address overflow")?;
        let expected = &message[offset..offset + count as usize];
        let bytes = verify_write(held, write, address, write_rip, expected)?;
        lengths.push(bytes.len());
        stdout.extend_from_slice(&bytes);
    }
    if !stdout.len().is_multiple_of(message.len()) {
        return Err("Darwin main exited during a partial payload".into());
    }
    Ok((stdout, lengths))
}

fn verify_write(
    held: &structured_record,
    write: &structured_record,
    buffer: u64,
    write_rip: &str,
    expected: &[u8],
) -> Result<Vec<u8>, String> {
    let count = expected.len() as u64;
    let event = "kernel.darwin_application_test.held";
    require_control_header(
        held,
        event,
        &[
            "selector",
            "fd",
            "buffer",
            "count",
            "return_rip",
            "user",
            "bytes_verified",
            "blocked",
        ],
    )?;
    require_string(held, event, "selector", "0x2000004")?;
    require_string(held, event, "buffer", &format!("{buffer:#x}"))?;
    require_string(held, event, "return_rip", write_rip)?;
    for (name, value) in [
        ("fd", 1),
        ("count", count),
        ("user", 1),
        ("bytes_verified", count),
        ("blocked", 1),
    ] {
        require_number(held, event, name, value)?;
    }

    let event = "kernel.darwin_application_test.write";
    require_control_header(write, event, &["value", "secondary", "carry", "stdout_hex"])?;
    require_number(write, event, "value", count)?;
    require_number(write, event, "secondary", 0)?;
    require_number(write, event, "carry", 0)?;
    let hex = required_string(write, event, "stdout_hex")?;
    let mut stdout = vec![0; expected.len()];
    if hex.len() != 2 * stdout.len()
        || !hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("Darwin stdout must contain the declared bytes in lowercase hex".into());
    }
    for (i, byte) in stdout.iter_mut().enumerate() {
        *byte =
            u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|_| "invalid Darwin stdout")?;
    }
    if stdout != expected {
        return Err("Darwin stdout differs from the fixture message".into());
    }

    Ok(stdout)
}

fn verify_main_return(record: &structured_record, exit_pc: u64) -> Result<(), String> {
    let event = "kernel.darwin_application_test.returned";
    require_control_header(record, event, &["main_return", "exit_return", "status"])?;
    // MOV EAX,EDI and CALL rel32 occupy seven bytes between return sites.
    let main_pc = exit_pc
        .checked_sub(7)
        .ok_or("invalid Darwin main return PC")?;
    require_string(record, event, "main_return", &format!("{main_pc:#x}"))?;
    require_string(record, event, "exit_return", &format!("{exit_pc:#x}"))?;
    require_number(record, event, "status", 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> String {
        native_application_smoke::tests::valid_transcript()
            .lines()
            .take(8)
            .chain([
                r#"{"schema":1,"event":"kernel.darwin_application_test.ready","level":"info","entry":"0x100000168","stack":"0x7ffefff00000","image_bytes":446,"reserved_bytes":4294967296}"#,
                r#"{"schema":1,"event":"kernel.darwin_application_test.refused","level":"info","selector":"0x2000004","fd":4294967295,"buffer":"0x1000001b4","count":10,"return_rip":"0x100000181","value":9,"rdx":10,"carry":1,"bytes_accepted":0}"#,
                r#"{"schema":1,"event":"kernel.darwin_application_test.held","level":"info","selector":"0x2000004","fd":1,"buffer":"0x1000001b4","count":10,"return_rip":"0x10000019c","user":1,"bytes_verified":10,"blocked":1}"#,
                r#"{"schema":1,"event":"kernel.darwin_application_test.write","level":"info","value":10,"secondary":0,"carry":0,"stdout_hex":"616e6f6d616c6f75730a"}"#,
                r#"{"schema":1,"event":"kernel.darwin_application_test.exit","level":"info","selector":"0x2000001","status":0,"return_rip":"0x1000001b2"}"#,
                r#"{"schema":1,"event":"kernel.darwin_application_test.passed","level":"info","traps":3,"replies":2,"exits":1,"resources_restored":1}"#,
            ])
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn current_boot(legacy: &str) -> String {
        let mut lines: Vec<_> = legacy.lines().collect();
        lines.insert(5, r#"{"schema":1,"event":"kernel.network_device","level":"info","opened":false,"refusal":"absent","mac":"00:00:00:00:00:00","buffers":0,"kept":false}"#);
        lines.splice(8..8, [
            r#"{"schema":1,"event":"kernel.network_device.armed","level":"info","published":false,"line":255,"unmasked":false,"serviced":0,"unreadable":0,"last_signal":0,"pin_asserted":false,"still_unmasked":false}"#,
            r#"{"schema":1,"event":"kernel.network_device.question","level":"info","asked":false,"why_unasked":"no_address_of_ours","frames":0,"answered":false,"holder_matches_what_we_knew":false,"polls":0}"#,
            r#"{"schema":1,"event":"kernel.network_device.clock","level":"info","reading_available":true,"refused_before_arming":false,"refusals":0,"grants":11,"before":0,"after":1,"advanced":true,"reads":10,"ticks_a_second":99}"#,
            r#"{"schema":1,"event":"kernel.network_device.expiry","level":"info","reading_available":true,"held_with_a_time":true,"waiting_before":1,"unknown_time_before":0,"longest_wait_before":0,"swept_early":0,"waited_ticks":101,"reads":1024,"swept":1,"waiting_after":0,"longest_wait_after":0,"waits_for":100}"#,
            r#"{"schema":1,"event":"kernel.network_device.renewal","level":"info","lease_seconds":0,"lease_named":false,"moment_is_known":false,"moment":0,"asked":false,"to_a_known_server":false,"refusal":"no_address_of_ours","acknowledged":false,"granted_again_for":0,"polls":0,"renewals":0}"#,
        ]);
        lines.join("\n")
    }

    fn write_pair(address: u64, bytes: &[u8]) -> [structured_record; 2] {
        let n = bytes.len();
        let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        [
            format!(r#"{{"schema":1,"event":"kernel.darwin_application_test.held","level":"info","selector":"0x2000004","fd":1,"buffer":"{address:#x}","count":{n},"return_rip":"0x4321","user":1,"bytes_verified":{n},"blocked":1}}"#),
            format!(r#"{{"schema":1,"event":"kernel.darwin_application_test.write","level":"info","value":{n},"secondary":0,"carry":0,"stdout_hex":"{hex}"}}"#),
        ].map(|line| json_parser::new(&line).parse_record().unwrap())
    }

    #[test]
    fn darwin_main_preserves_write_boundaries_and_restarts_only_after_a_full_payload() {
        let message = b"a\0\xff";
        let check =
            |records: &[structured_record]| verify_writes(records, 0x1000, message, "0x4321");
        let mut records = Vec::from(write_pair(0x1000, &message[..1]));
        assert!(check(&records).is_err());
        records.extend(write_pair(0x1001, &message[1..]));
        assert_eq!(check(&records).unwrap(), (message.to_vec(), vec![1, 2]));
        records.extend(write_pair(0x1000, message));
        assert_eq!(check(&records).unwrap(), (message.repeat(2), vec![1, 2, 3]));
        for (address, data) in [
            (0x1000, &message[1..]),
            (0x1002, &message[1..]),
            (0x1001, &b"aa"[..]),
            (0x1001, &b"\0\xffa"[..]),
            (0x1001, &b""[..]),
        ] {
            let mut changed = Vec::from(write_pair(0x1000, &message[..1]));
            changed.extend(write_pair(address, data));
            assert!(check(&changed).is_err());
        }
        records.swap(2, 3);
        assert!(check(&records).is_err());
        records.pop();
        assert!(check(&records).is_err());
    }

    #[test]
    fn darwin_main_limits_the_write_count_and_total_output_independently() {
        let mut records = Vec::new();
        let check = |records: &[structured_record], message: &[u8]| {
            verify_writes(records, 0x1000, message, "0x4321")
        };
        assert!(check(&records, b"a").is_err());
        for _ in 0..8 {
            records.extend(write_pair(0x1000, b"a"));
            check(&records, b"a").unwrap();
        }
        records.extend(write_pair(0x1000, b"a"));
        assert!(check(&records, b"a").is_err());

        let message = [0xff; 128];
        let mut records = Vec::from(write_pair(0x1000, &message));
        records.extend(write_pair(0x1000, &message));
        assert_eq!(check(&records, &message).unwrap().0.len(), 256);
        records.extend(write_pair(0x1000, &message));
        assert!(check(&records, &message).is_err());
    }

    #[test]
    fn darwin_main_requires_one_reply_per_write_and_one_additional_exit_trap() {
        let text = r#"{"schema":1,"event":"kernel.darwin_application_test.passed","level":"info","traps":4,"replies":3,"exits":1,"resources_restored":1}"#;
        let check =
            |text: &str, n| verify_passed(&json_parser::new(text).parse_record().unwrap(), n);
        check(text, 3).unwrap();
        assert!(check(text, 2).is_err());
        for (key, value) in [
            ("traps", 4),
            ("replies", 3),
            ("exits", 1),
            ("resources_restored", 1),
        ] {
            let bad = text.replace(&format!(r#""{key}":{value}"#), &format!(r#""{key}":0"#));
            assert!(check(&bad, 3).is_err());
        }
    }

    #[test]
    fn darwin_main_requires_the_two_shim_pcs_and_a_zero_return() {
        let text = r#"{"schema":1,"event":"kernel.darwin_application_test.returned","level":"info","main_return":"0x1000613f6","exit_return":"0x1000613fd","status":0}"#;
        let check = |text: &str, pc| {
            verify_main_return(&json_parser::new(text).parse_record().unwrap(), pc)
        };
        let pc = 0x1_0006_13fd;
        check(text, pc).unwrap();
        assert!(check(text, pc + 4096).is_err());
        assert!(check(text, 1).is_err());
        for (old, new) in [
            ("0x1000613f6", "0x1000613fd"),
            ("0x1000613fd", "0x1000613f6"),
            ("returned", "refused"),
            ("info", "error"),
            (r#""status":0"#, r#""status":1"#),
            (r#""status":0"#, r#""status":0,"errno":9"#),
        ] {
            assert!(check(&text.replace(old, new), pc).is_err(), "{old}");
        }
    }

    #[test]
    fn darwin_live_boot_requires_every_network_report_in_order() {
        let legacy = valid();
        let log = current_boot(&legacy);
        let live =
            |text: &str| verify_evidence(profile::application, text, None, boot::source::live);
        assert!(live(&legacy).is_err());
        verify_records(profile::application, &legacy).unwrap();
        verify_records(profile::application, &log).unwrap();
        let evidence = live(&log).unwrap();
        assert_eq!(evidence.free_frames, 20_000);
        assert_eq!(&evidence.stdout, b"anomalous\n");
        let lines: Vec<_> = log.lines().collect();
        for index in [5, 8, 9, 10, 11, 12] {
            let mut short = lines.clone();
            short.remove(index);
            let mut duplicate = lines.clone();
            duplicate.insert(index, lines[index]);
            let mut reordered = lines.clone();
            reordered.swap(index, index + 1);
            for changed in [short, duplicate, reordered] {
                let text = changed.join("\n");
                assert!(live(&text).is_err());
                assert!(verify_records(profile::application, &text).is_err());
            }
        }
    }

    #[test]
    fn darwin_rejects_inconsistent_no_device_reports() {
        let log = current_boot(&valid());
        for (before, after) in [
            (r#""opened":false"#, r#""opened":true"#),
            (r#""refusal":"absent""#, r#""refusal":"absent","extra":0"#),
            (r#""line":255"#, r#""line":5"#),
            (r#""answered":false"#, r#""answered":true"#),
            (r#""grants":11"#, r#""grants":10"#),
            (r#""after":1"#, r#""after":0"#),
            (
                r#""reads":10,"ticks_a_second"#,
                r#""reads":4194305,"ticks_a_second"#,
            ),
            (r#""reads":1024"#, r#""reads":67108865"#),
            (r#""waited_ticks":101"#, r#""waited_ticks":100"#),
            (r#""swept":1"#, r#""swept":0"#),
            (r#""acknowledged":false"#, r#""acknowledged":true"#),
            (
                "kernel.network_device.renewal",
                "kernel.network_device.unexpected",
            ),
        ] {
            let changed = log.replacen(before, after, 1);
            assert_ne!(changed, log, "{before}");
            assert!(
                verify_records(profile::application, &changed).is_err(),
                "{after}"
            );
        }
    }

    fn valid_runtime() -> String {
        let transcript = valid()
            .replace(r#""image_bytes":446"#, r#""image_bytes":768"#)
            .replace("0x1000001b4", "0x100000230")
            .replace("0x100000181", "0x100000255")
            .replace("0x10000019c", "0x100000255")
            .replace("0x1000001b2", "0x100000286");
        let mut lines: Vec<_> = transcript.lines().collect();
        lines.insert(13, r#"{"schema":1,"event":"kernel.darwin_application_test.runtime","level":"info","errno_address":"0x7ffeffeffff0","errno_before":0,"errno_after_error":9,"errno_after_success":9,"failure_result":"0xffffffffffffffff","success_result":10}"#);
        lines.join("\n")
    }

    fn valid_c() -> String {
        valid_runtime()
            .replace("0x100000168", "0x1000002b0")
            .replace(r#""image_bytes":768"#, r#""image_bytes":1025"#)
            .replace("0x100000230", "0x1000003f6")
            .replace("0x100000255", "0x100000374")
            .replace("0x100000286", "0x1000003a4")
            .replace(
                r#""success_result":10"#,
                r#""success_result":10,"caller":"c11""#,
            )
    }

    fn valid_dynamic() -> String {
        let transcript = valid_c()
            .replace("0x1000002b0", "0x1000003c0")
            .replace(r#""image_bytes":1025"#, r#""image_bytes":8568"#)
            .replace("0x1000003f6", "0x100000482")
            .replace("0x100000374", "0x100003225")
            .replace("0x1000003a4", "0x100003255")
            .replace("c11", "c11-dynamic");
        let mut lines: Vec<_> = transcript.lines().collect();
        lines.insert(9,r#"{"schema":1,"event":"kernel.darwin_application_test.bound","level":"info","library_base":"0x100003000","library_bytes":4424,"got":"0x100001000","__exit":"0x10000323f","___error":"0x100003257","_write":"0x100003210"}"#);
        lines.join("\n")
    }

    fn valid_startup() -> String {
        let transcript = valid_dynamic()
            .replace("0x1000003c0", "0x1000003f8")
            .replace("0x100000482", "0x1000004de")
            .replace("0x100003225", "0x10000338d")
            .replace("0x100003255", "0x1000033bd")
            .replace("4424", "8632")
            .replace("0x10000323f", "0x1000033a7")
            .replace("0x100003257", "0x100006340")
            .replace("0x100003210", "0x100003378")
            .replace("c11-dynamic", "c11-startup");
        let mut lines: Vec<_> = transcript.lines().collect();
        lines.insert(10,r#"{"schema":1,"event":"kernel.darwin_application_test.initialized","level":"info","reply_base":"0x100006000","reply_bytes":8584,"ny_target":"0x100006350","rebase_slot":"0x100007000","rebase_target":"0x1000063b0","first_init":"0x100006386","second_init":"0x1000033bf","marker":"0x626f756e64000002"}"#);
        lines.join("\n")
    }

    #[test]
    fn startup_replay_requires_exact_providers_rebase_and_order() {
        let log = valid_startup();
        verify_records(profile::startup, &log).unwrap();
        for (before, after) in [
            ("0x1000003f8", "0x1000003c0"),
            ("8632", "4424"),
            ("0x1000033a7", "0x10000323f"),
            ("0x100006340", "0x100003340"),
            ("0x100003378", "0x100003210"),
            ("0x100006000", "0x100003000"),
            ("8584", "8585"),
            ("0x100006350", "0x100006340"),
            ("0x100007000", "0x100004000"),
            ("0x1000063b0", "0x3b0"),
            ("0x100006386", "0x1000033bf"),
            ("0x1000033bf", "0x100006386"),
            ("0x626f756e64000002", "0x7265706c79000001"),
            ("c11-startup", "c11-dynamic"),
            ("0x1000004de", "0x100000482"),
            ("0x10000338d", "0x100003225"),
            ("0x1000033bd", "0x100003255"),
            (".initialized", ".bound"),
            ("rebase_slot", "ny_target"),
        ] {
            assert!(log.contains(before));
            assert!(
                verify_records(profile::startup, &log.replacen(before, after, 1)).is_err(),
                "{before}"
            );
        }
        let mut lines: Vec<_> = log.lines().collect();
        lines.swap(9, 10);
        assert!(verify_records(profile::startup, &lines.join("\n")).is_err());
        lines.remove(9);
        assert!(verify_records(profile::startup, &lines.join("\n")).is_err());
    }

    #[test]
    fn dynamic_evidence_requires_exact_library_mapping_and_caller() {
        let log = valid_dynamic();
        verify_records(profile::dynamic, &log).unwrap();
        for (before, after) in [
            ("0x1000003c0", "0x1000002b0"),
            ("8568", "1025"),
            ("0x100003000", "0x100002000"),
            ("4424", "4423"),
            ("0x100001000", "0x100001008"),
            ("0x10000323f", "0x100003210"),
            ("0x100003257", "0x10000323f"),
            ("0x100003210", "0x100003257"),
            ("_write", "___error"),
            ("0x100000482", "0x1000003f6"),
            ("0x100003225", "0x100000374"),
            ("0x100003255", "0x1000003a4"),
            ("c11-dynamic", "c11"),
            (".bound", ".ready"),
        ] {
            assert!(log.contains(before));
            assert!(
                verify_records(profile::dynamic, &log.replacen(before, after, 1)).is_err(),
                "{before}"
            );
        }
        let mut lines: Vec<_> = log.lines().collect();
        lines.swap(9, 10);
        assert!(verify_records(profile::dynamic, &lines.join("\n")).is_err());
        lines.remove(10);
        assert!(verify_records(profile::dynamic, &lines.join("\n")).is_err());
    }

    #[test]
    fn darwin_c_replay_binds_the_caller_identity_entry_and_both_calls() {
        let transcript = valid_c();
        for (before, after) in [
            ("0x1000002b0", "0x100000168"),
            (r#""image_bytes":1025"#, r#""image_bytes":768"#),
            ("0x1000003f6", "0x100000230"),
            ("0x100000374", "0x100000255"),
            ("0x1000003a4", "0x100000286"),
            (r#","caller":"c11""#, ""),
            (r#""caller":"c11""#, r#""caller":"assembly""#),
            (r#""caller":"c11""#, r#""caller":11"#),
            (r#""caller":"c11""#, r#""caller":"c11","caller":"c11""#),
            (r#""errno_before":0"#, r#""errno_before":9"#),
            (r#""errno_after_error":9"#, r#""errno_after_error":0"#),
            (r#""errno_after_success":9"#, r#""errno_after_success":0"#),
            ("0xffffffffffffffff", "0xffffffff"),
            (r#""success_result":10"#, r#""success_result":4294967306"#),
        ] {
            assert!(transcript.contains(before));
            for (index, _) in transcript.match_indices(before) {
                let mut changed = transcript.clone();
                changed.replace_range(index..index + before.len(), after);
                assert!(
                    verify_records(profile::c, &changed).is_err(),
                    "{after} at {index}"
                );
            }
        }
        // Assembly records must reject the extra field, even at the correct
        // assembly entry and return addresses.
        let changed = valid_runtime().replace(
            r#""success_result":10"#,
            r#""success_result":10,"caller":"c11""#,
        );
        assert!(verify_records(profile::runtime, &changed).is_err());
    }

    #[test]
    fn darwin_runtime_replay_requires_the_bound_call_sites_and_errno_results() {
        let transcript = valid_runtime();
        assert!(verify_records(profile::application, &transcript).is_err());
        assert!(verify_records(profile::runtime, &valid()).is_err());
        for (before, after) in [
            (r#""image_bytes":768"#, r#""image_bytes":446"#),
            ("0x100000230", "0x1000001b4"),
            ("0x100000255", "0x10000019c"),
            ("0x100000286", "0x1000001b2"),
            (
                "kernel.darwin_application_test.runtime",
                "kernel.darwin_application_test.passed",
            ),
            ("0x7ffeffeffff0", "0x7ffeffeffff8"),
            (r#""errno_before":0"#, r#""errno_before":9"#),
            (r#""errno_before":0,"#, ""),
            (r#""errno_after_error":9"#, r#""errno_after_error":0"#),
            (r#""errno_after_success":9"#, r#""errno_after_success":0"#),
            (
                r#""errno_after_success":9"#,
                r#""errno_after_success":9,"extra":0"#,
            ),
            ("0xffffffffffffffff", "0xffffffff"),
            (r#""success_result":10"#, r#""success_result":0"#),
            (
                r#""success_result":10"#,
                r#""success_result":10,"success_result":10"#,
            ),
        ] {
            assert!(transcript.contains(before));
            for (index, _) in transcript.match_indices(before) {
                let mut changed = transcript.clone();
                changed.replace_range(index..index + before.len(), after);
                assert!(
                    verify_records(profile::runtime, &changed).is_err(),
                    "{after} at {index}"
                );
            }
        }
    }

    #[test]
    fn darwin_requires_a_refusal_then_one_write_and_exit_after_the_complete_boot() {
        for (kind, transcript) in [
            (profile::application, valid()),
            (profile::runtime, valid_runtime()),
            (profile::c, valid_c()),
            (profile::dynamic, valid_dynamic()),
            (profile::startup, valid_startup()),
        ] {
            for other in profiles {
                if other != kind {
                    assert!(
                        verify_records(other, &transcript).is_err(),
                        "{other:?} accepted {kind:?}"
                    );
                }
            }
            let evidence = verify_records(kind, &transcript).unwrap();
            assert_eq!(evidence.free_frames, 20_000);
            assert_eq!(&evidence.stdout, b"anomalous\n");
            verify_records(kind, &transcript.replace('\n', "\r\n")).unwrap();
            verify_records(kind, &format!("{transcript}\n")).unwrap();
            assert!(verify_records(kind, &format!("\n{transcript}")).is_err());
            assert!(verify_records(kind, &format!(" {transcript}")).is_err());
            assert!(verify_records(kind, &format!("{transcript} ")).is_err());
            let lines: Vec<_> = transcript.lines().collect();
            for index in 0..lines.len() {
                let mut changed = lines.clone();
                changed.remove(index);
                assert!(verify_records(kind, &changed.join("\n")).is_err());
                let mut changed = lines.clone();
                changed.insert(index, lines[index]);
                assert!(verify_records(kind, &changed.join("\n")).is_err());
                let mut changed = lines.clone();
                changed.swap(index, (index + 1) % lines.len());
                assert!(verify_records(kind, &changed.join("\n")).is_err());
            }
            for extra in ["anomalous", "{}", "partial", &" ".repeat(transcript_limit)] {
                assert!(verify_records(kind, &format!("{transcript}\n{extra}")).is_err());
            }
        }
    }

    #[test]
    fn darwin_rejects_changed_addresses_replies_and_incomplete_evidence() {
        let transcript = valid();
        for (before, after) in [
            ("0x100000168", "0x400168"),
            ("0x7ffefff00000", "0x7fff0000"),
            (r#""image_bytes":446"#, r#""image_bytes":445"#),
            ("4294967296", "4294967295"),
            ("0x2000004", "0x4"),
            ("0x1000001b4", "0x1000001b5"),
            ("0x100000181", "0x10000019c"),
            ("0x1000001b2", "0x1000001b4"),
            (r#""fd":4294967295"#, r#""fd":1"#),
            (r#""value":9"#, r#""value":10"#),
            (r#""value":9"#, r#""value":-9"#),
            (r#""value":9"#, r#""value":4294967305"#),
            (r#""rdx":10"#, r#""rdx":0"#),
            (r#""rdx":10"#, r#""rdx":4294967306"#),
            (r#""rdx":10"#, r#""secondary":0"#),
            (r#""carry":1"#, r#""carry":0"#),
            (r#""bytes_accepted":0"#, r#""bytes_accepted":10"#),
            (
                r#""bytes_accepted":0"#,
                r#""bytes_accepted":0,"stdout_hex":"""#,
            ),
            ("0x10000019c", "0x10000017e"),
            (r#""fd":1"#, r#""fd":2"#),
            (r#""fd":1"#, r#""fd":1,"fd":1"#),
            (r#""count":10"#, r#""count":9"#),
            (r#""user":1"#, r#""user":true"#),
            (r#""bytes_verified":10"#, r#""bytes_verified":0"#),
            (r#""blocked":1"#, r#""blocked":0"#),
            (r#""value":10"#, r#""value":9"#),
            (r#""carry":0"#, r#""carry":1"#),
            (r#""secondary":0"#, r#""secondary":1"#),
            (r#""secondary":0"#, r#""secondary":4294967296"#),
            ("616e6f6d616c6f75730a", "616e6f6d616c6f757300"),
            ("616e6f6d616c6f75730a", "616e6f6d616c6f75730A"),
            ("616e6f6d616c6f75730a", "616e6f6d616c6f7573"),
            ("616e6f6d616c6f75730a", "616e6f6d616c6f7573zz"),
            ("0x2000001", "0x2000004"),
            (r#""status":0"#, r#""status":1"#),
            (r#""traps":3"#, r#""traps":2"#),
            (r#""replies":2"#, r#""replies":1"#),
            (r#""exits":1"#, r#""exits":0"#),
            (r#""resources_restored":1"#, r#""resources_restored":0"#),
            (r#""exits":1"#, r#""exits":1,"private":1"#),
        ] {
            // Fields shared by the refused and successful writes must each
            // be validated independently.
            assert!(transcript.contains(before));
            for (index, _) in transcript.match_indices(before) {
                let mut changed = transcript.clone();
                changed.replace_range(index..index + before.len(), after);
                assert!(
                    verify_records(profile::application, &changed).is_err(),
                    "{after} at {index}"
                );
            }
        }
    }

    #[test]
    fn syscall_must_save_user_rsp_then_load_the_trusted_stack() {
        let mut prefix = [0x48, 0x89, 0x25, 0, 0, 0, 0, 0x48, 0x8b, 0x25, 0, 0, 0, 0];
        prefix[3..7].copy_from_slice(&(-23i32).to_le_bytes());
        prefix[10..].copy_from_slice(&16i32.to_le_bytes());
        let check = |bytes: &[u8]| check_stack_switch(bytes, 0x1000, 0x100e, 0xff0, 0x101e);
        check(&prefix).unwrap();
        assert!(check(&prefix[..13]).is_err());
        assert!(check_stack_switch(&prefix, 0x1000, 0x100f, 0xff0, 0x101e).is_err());
        for i in 0..prefix.len() {
            let mut changed = prefix;
            changed[i] ^= 1;
            assert!(check(&changed).is_err());
        }
    }

    #[test]
    fn syscall_requires_a_single_dispatch_followed_by_iretq() {
        let call = " 1000: callq 2000 <x86_64_linux_syscall_dispatch>";
        let ret = " 1005: iretq";
        check_dispatch(&format!("{call}\n{ret}")).unwrap();
        for bad in [
            format!("{ret}\n{call}"),
            format!("{call}\n{call}\n{ret}"),
            format!("{call}\n{ret}\n{ret}"),
            format!("{call}\n 1004: swapgs\n{ret}"),
            format!("{call}\n 1005: sysretq"),
            format!(" 1000: call 2000 <other>\n{ret}"),
            call.to_owned(),
        ] {
            assert!(check_dispatch(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn unrelated_payload_selectors_decline_a_darwin_build() {
        // These selectors are also used indirectly by derived images. Check
        // both input orders so a mixed list cannot silently pick a payload.
        for (other, choose) in [
            (
                desktop_dev::feature,
                desktop_dev::selected as fn(&[&str]) -> bool,
            ),
            (workspace_dev::feature, workspace_dev::selected),
            (dispatcher_smoke::feature, dispatcher_smoke::selected),
            (
                application_profile_smoke::feature,
                application_profile_smoke::selected,
            ),
            (mixed_workspace::feature, mixed_workspace::selected),
            (
                owned_dispatcher_smoke::feature,
                owned_dispatcher_smoke::selected,
            ),
            (
                owned_multi_region_smoke::feature,
                owned_multi_region_smoke::selected,
            ),
            (owned_source_smoke::feature, owned_source_smoke::selected),
            (owned_tls_smoke::feature, owned_tls_smoke::selected),
            (owned_workspace::feature, owned_workspace::selected),
            (owned_workspace_cpu::feature, owned_workspace_cpu::selected),
            (ny_object_smoke::feature, ny_object_smoke::selected),
            (
                native_application_smoke::feature,
                native_application_smoke::selected,
            ),
            (
                native_program_smoke::feature,
                native_program_smoke::selected,
            ),
            (
                native_manifest_smoke::feature,
                native_manifest_smoke::selected,
            ),
            (
                elf_application_smoke::feature,
                elf_application_smoke::selected,
            ),
            (
                linux_application_smoke::feature,
                linux_application_smoke::selected,
            ),
            (
                veil_application_smoke::feature,
                veil_application_smoke::selected,
            ),
            (
                linux_loader_entry_smoke::feature,
                linux_loader_entry_smoke::selected,
            ),
            (
                source_execute_smoke::feature,
                source_execute_smoke::selected,
            ),
            (source_write_smoke::feature, source_write_smoke::selected),
            (source_zero_smoke::feature, source_zero_smoke::selected),
        ] {
            assert!(choose(&[other]), "{other}");
            // Standalone selectors can run before Cargo expands dependencies.
            for mixed in [
                [feature, other],
                [other, feature],
                [runtime_feature, other],
                [other, runtime_feature],
                [c_feature, other],
                [other, c_feature],
                [dynamic_feature, other],
                [other, dynamic_feature],
                [discovery_feature, other],
                [other, discovery_feature],
                [startup_feature, other],
                [other, startup_feature],
            ] {
                assert!(selected(&mixed).is_none() && !choose(&mixed), "{mixed:?}");
                let expanded = build_feature_dependencies(&mixed);
                assert!(
                    selected(&expanded).is_none() && !choose(&expanded),
                    "{expanded:?}"
                );
            }
        }
    }

    #[test]
    fn only_the_standalone_darwin_kernel_may_contain_the_payload() {
        assert_eq!(selected(&[feature]), Some(profile::application));
        assert_eq!(
            selected(&[feature, runtime_feature]),
            Some(profile::runtime)
        );
        assert_eq!(
            build_feature_dependencies(&[runtime_feature]),
            [feature, runtime_feature]
        );
        assert!(selected(&[runtime_feature]).is_none());
        let c_features = [feature, runtime_feature, c_feature];
        let dynamic = [feature, runtime_feature, c_feature, dynamic_feature];
        let startup = [
            feature,
            runtime_feature,
            c_feature,
            dynamic_feature,
            startup_feature,
        ];
        assert_eq!(selected(&startup), Some(profile::startup));
        assert_eq!(build_feature_dependencies(&[startup_feature]), startup);
        assert!(selected(&[startup_feature]).is_none());
        assert!(selected(&[feature, runtime_feature, c_feature, startup_feature]).is_none());
        assert_eq!(selected(&dynamic), Some(profile::dynamic));
        assert_eq!(build_feature_dependencies(&[dynamic_feature]), dynamic);
        assert!(selected(&[dynamic_feature]).is_none());
        assert!(selected(&[feature, runtime_feature, dynamic_feature]).is_none());
        assert_eq!(selected(&c_features), Some(profile::c));
        assert_eq!(build_feature_dependencies(&[c_feature]), c_features);
        assert_eq!(
            build_feature_dependencies(&[feature, c_feature]),
            c_features
        );
        assert_eq!(
            build_feature_dependencies(&[runtime_feature, c_feature]),
            c_features
        );
        assert_eq!(build_feature_dependencies(&c_features), c_features);
        assert!(selected(&[c_feature]).is_none());
        assert!(selected(&[feature, c_feature]).is_none());
        assert!(selected(&[runtime_feature, c_feature]).is_none());
        assert!(selected(all_kernel_features).is_none());
        assert!(selected(&[feature, linux_application_smoke::feature]).is_none());
        verify_absent("kernel_main T 1000 10", b"normal").unwrap();
        assert!(verify_absent(payload, b"normal").is_err());
        assert!(verify_absent("", b"opt/anomalous-darwin-client").is_err());
        assert!(verify_absent("kernel::darwin_discovery", b"normal").is_err());
        assert!(verify_absent("", b"kernel.darwin_application_test.held").is_err());
        assert!(verify_absent("", &darwin_process::fixture()).is_err());
        assert!(verify_absent("kernel::darwin_runtime_test", b"normal").is_err());
        assert!(verify_absent("", &darwin_process::image_with_code(&[0xab; 408])).is_err());
        assert!(verify_absent("kernel::darwin_c_test", b"normal").is_err());
        assert!(verify_absent("kernel::darwin_dynamic_test", b"normal").is_err());
        assert!(verify_absent("", b"@rpath/libanomalous_darwin.dylib").is_err());
        assert!(verify_absent(library_symbol, b"normal").is_err());
        assert!(verify_absent(reply_symbol, b"normal").is_err());
        assert!(verify_absent("kernel::darwin_startup_test", b"normal").is_err());
        assert!(verify_absent("", b"@rpath/libanomalous_reply.dylib").is_err());
        let image = darwin_process::image_with_entry(&[0xab; 665], 0x1_0000_02b0);
        assert!(verify_absent("", &image).is_err());
        assert_eq!(image.len(), 1025);
        assert_eq!(
            anomalous_macho_adapter::inspect(&image).unwrap().entry(),
            anomalous_macho_adapter::entry_point::unix_thread {
                instruction_pointer: 0x1_0000_02b0,
                stack_pointer: 0x7ffe_fff0_0000,
            }
        );
    }
}
