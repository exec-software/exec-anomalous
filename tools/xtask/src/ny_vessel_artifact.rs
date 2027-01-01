//! Build-time preparation of the Ny rite vessel's payload.
//!
//! Distinct from `ny_object_artifact`, which prepares ADR 0049's qualified
//! fixture and stays pinned to its own generation and its own emission shape.
//! This one prepares a vessel built on the freestanding ABI the toolchain now
//! ships: an object entered through `__ny_entry`, linked against the runtime
//! from the pinned generation, with no libc stubs and no reverse-engineered
//! hook signatures.
//!
//! This is a host inspector and payload builder. It is not an executable
//! loader, a general Ny runtime, or a validator of arbitrary objects.
use super::*;

pub(super) mod console;

/// The Ny runtime generation this vessel is built from, by manifest hash.
/// Refresh with `scripts/refresh-ny-runtime.sh` and re-pin deliberately.
const generation: &str = "5ce04b9c771b5f2e159336433cecdd075eea1b35753401950a6f6e0da93d9551";
const pinned_tools: [(&str, &str); 3] = [
    (
        "nilcompiler",
        "9a1f4feb38bfae5036180ebcf486b0123fd87b8f1e9a2138a76cff8211a8a86b",
    ),
    (
        "nilassembler",
        "97baf687d2cea57b6d9f568326094d647ee6a126a99c2f70127cc40a6240ed01",
    ),
    (
        "nilinterpreter",
        "0014a59e6fa6df95e7c47ed4a80224b56103fbbbb12ec88e5badc935c0e060e0",
    ),
];
/// The archive the vessel links. Pinned separately from the manifest so a
/// generation that changed only this file is still rejected.
pub(super) const pinned_runtime: (&str, &str) = (
    "nillib/native/libnilruntime_freestanding.a",
    "e9cfa0dfab9009bf23ec76369be2dc43af43dd1cbf0cbc76aac37bbea4a34a51",
);

/// The vessel's memory map, in the user window the kernel maps it into. It is
/// above the 512 GiB boundary because the first page-table entry is the
/// kernel's own branch and a user mapping there is refused, which is why the
/// object is emitted for the large code model below.
pub(super) const user_window: u64 = 0x0000_6000_0000_0000;
pub(super) const image_base: u64 = user_window + 0x1000;
/// The code occupies two pages. One sufficed until the vessel gained a
/// failure path; the kernel maps the pair as one extent, so this costs no
/// mapping against the three a circle admits.
pub(super) const image_pages: u64 = 2;
pub(super) const page_size: u64 = 0x1000;

/// What the vessel is expected to produce, stated once. The vessel writes
/// three times: the message it composed, a line saying it saw the first rite
/// commit what it sent -- which it only does if the returned count matched --
/// and a Matrix answer composed around the line the kernel delivered. The
/// transcript oracle takes its byte counts from these rather than repeating
/// them, so a change to what the vessel says cannot pass by agreeing with
/// itself in one place and not the other.
pub(super) const expected_first_message: &[u8] = b"Anomalous vessel speaks through a rite";
pub(super) const expected_second_message: &[u8] = b"ny saw the rite succeed";
pub(super) const expected_third_message: &[u8] = b"ny heard: say it back";
/// The line the kernel hands the vessel. Its image cannot contain this, so the
/// third message's length is the evidence that it arrived.
pub(super) const expected_delivered_message: &[u8] = b"say it back";
pub(super) const expected_exit_code: i32 = 42;

/// Exactly what this vessel's object is allowed to need: the five native
/// runtime ABI hooks, three more because it allocates, and the symbols the
/// vessel's own Anomalous half defines. No libc name may appear beside them,
/// and no further host symbol may arrive unnoticed -- the surface Ny can reach
/// is seven rites, one mode cell and a bounded text comparator.
///
/// The three link rites were added by ADR 0176. The whole value of pinning this
/// is that widening it is a deliberate act: a vessel that could quietly import
/// one more host symbol is a vessel whose authority surface nobody is
/// measuring, so this list failing is the guard working and not an obstacle.
const expected_object_imports: [&str; 17] = [
    "anomalous_rite_console_write",
    "anomalous_rite_display_fill",
    "anomalous_rite_endpoint_receive",
    "anomalous_rite_endpoint_send",
    "anomalous_rite_input_read",
    "anomalous_rite_port_declare",
    "anomalous_rite_yield",
    "anomalous_vessel_mode",
    "anomalous_vessel_text_equal",
    "nyrt_abi_version",
    "nyrt_alloc",
    "nyrt_context_begin",
    "nyrt_context_end",
    "nyrt_fail",
    "nyrt_mem_copy",
    "nyrt_profile_site",
    "nyrt_str_length",
];

/// The code, state and arena are adjacent. Derive their bounds from the
/// fixed addresses, so approval and header emission use the same profile.
#[derive(Clone, Copy)]
struct vessel_layout {
    magic: u64,
    state: u64,
    arena: u64,
    mailbox: u64,
}

const native_layout: vessel_layout = vessel_layout {
    magic: 0x4e59_5f56_4553_5331,
    state: image_base + image_pages * page_size,
    arena: user_window + 0x4000,
    mailbox: user_window + 0x5000,
};

/// Only a post-boot console catalog may select the large or expanded layout.
const large_layout: vessel_layout = vessel_layout {
    magic: 0x4e59_5f56_4553_5332,
    state: user_window + 0x9000,
    arena: user_window + 0xb000,
    mailbox: user_window + 0xf000,
};

const expanded_layout: vessel_layout = vessel_layout {
    magic: 0x4e59_5f56_4553_5333,
    state: user_window + 0x2_1000,
    arena: user_window + 0xc_1000,
    mailbox: user_window + 0x10_1000,
};

/// magic, image length, entry, peer entry, console return, input return,
/// yield return, exit return, failure, mode cell, fill return, declare return,
/// send return, receive return. Append new addresses at the end so existing
/// offsets stay fixed for the kernel reader.
pub(super) const header_bytes: usize = 14 * 8;

pub(super) struct artifact {
    layout: vessel_layout,
    /// The relocation-free wrapper the kernel link consumes.
    pub(super) object: PathBuf,
    /// The vessel's RX bytes, as they must appear in its code extent.
    pub(super) image: Vec<u8>,
    /// Addresses the kernel harness checks against its own mapping.
    pub(super) entry: u64,
    /// The door a second task is entered at. The same image serves both, so
    /// this is an address in the one code extent rather than a payload of its
    /// own.
    pub(super) peer_entry: u64,
    pub(super) failed: u64,
    pub(super) console_return: u64,
    pub(super) input_return: u64,
    pub(super) yield_return: u64,
    pub(super) exit_return: u64,
    /// The cell in the vessel's own state page that the host writes before
    /// entry to choose the run. Not an address in the code page, so it is
    /// bounds-checked against the writable profile instead.
    pub(super) mode_cell: u64,
    /// Where the display stub resumes. The drawing run returns through it, so
    /// the fixture can require the gate to have come from the stub it thinks
    /// it is answering rather than from anywhere in the image.
    pub(super) fill_return: u64,
    pub(super) declare_return: u64,
    pub(super) send_return: u64,
    pub(super) receive_return: u64,
}

pub(super) fn package_image(
    root: &Path,
    build: &Path,
    serial_peer: bool,
) -> Result<artifact, String> {
    let output = build.join("ny-vessel");
    fs::create_dir_all(&output).map_err(|e| format!("create Ny vessel directory: {e}"))?;
    let source = root.join("vessels/ny-vessel");
    let sdk = checked_sdk(root)?;

    let nil = output.join("vessel.nil");
    let vessel_object = output.join("vessel.o");
    let entry_object = output.join("entry.o");
    let elf = output.join("vessel.elf");
    let wrapper = output.join("payload.o");
    for path in [&nil, &vessel_object, &entry_object, &elf, &wrapper] {
        remove_optional_file(path)?;
    }

    run_stage(
        root,
        &sdk.join("nilcompiler"),
        &[
            "--no-bundle".into(),
            "--no-stdlib".into(),
            "--output".into(),
            nil.as_os_str().into(),
            source.join("vessel.ny").into_os_string(),
            source.join("reply.matrix").into_os_string(),
            root.join("oculus/src/oculus/lattice/stage-edges.mat")
                .into_os_string(),
        ],
        &output,
        "compiler",
        0,
        120,
    )?;
    check_matrix_response(&nil)?;
    // --freestanding emits __ny_entry and no C main. --no-red-zone is separate
    // and is required here because this kernel's interrupt entry does not
    // switch stacks for the vessel's own frames. --code-model large is what
    // lets the object be linked into the user window at all: the small model
    // materializes every address as a 32-bit absolute and the link fails on
    // the vessel's own string constants.
    run_stage(
        root,
        &sdk.join("nilassembler"),
        &[
            "--unmanaged".into(),
            "--freestanding".into(),
            "--no-red-zone".into(),
            "--code-model".into(),
            "large".into(),
            "--output".into(),
            vessel_object.as_os_str().into(),
            nil.as_os_str().into(),
        ],
        &output,
        "assembler",
        0,
        120,
    )?;

    // The emitted object must need the runtime ABI and nothing else. A libc
    // name here is the reverse-engineered-stub problem this vessel exists to
    // be free of, so it fails the build rather than being stubbed.
    check_object_imports(root, &vessel_object, &expected_object_imports)?;

    // The interpreter can no longer act as a semantic oracle for this vessel,
    // because the vessel reaches a symbol only a native object's host can
    // define. What it can do is state that limit rather than leave it implied:
    // the VM must refuse the host call by name, and a route that quietly
    // resolved it to something else would fail here.
    // Run it from the stage's own directory. The interpreter writes a crash
    // report beside its working directory when it refuses, and refusing is
    // what this stage requires, so running it from the repository root left a
    // stray report there on every build. The report is useful evidence; it
    // belongs with the other stage logs.
    run_stage(
        &output,
        &sdk.join("nilinterpreter"),
        &["--no-ai".into(), nil.as_os_str().into()],
        &output,
        "interpreter",
        1,
        300,
    )?;
    let refusal = fs::read_to_string(output.join("interpreter.stderr"))
        .map_err(|e| format!("read Ny vessel interpreter diagnostics: {e}"))?;
    if !refusal.contains("host-supplied symbol") {
        return Err(format!(
            "the interpreter must refuse the vessel's host symbols by name; \
             it said: {}",
            refusal.trim()
        ));
    }

    run_stage(
        root,
        Path::new("as"),
        &[
            "--64".into(),
            "--fatal-warnings".into(),
            "-o".into(),
            entry_object.as_os_str().into(),
            source.join("entry.S").into_os_string(),
        ],
        &output,
        "entry",
        0,
        120,
    )?;
    // --no-undefined and --orphan-handling=error together mean the vessel
    // cannot acquire an unnoticed dependency or an unplaced section: the
    // linker script names every section it admits and rejects the rest.
    run_stage(
        root,
        Path::new("ld"),
        &[
            "--build-id=none".into(),
            "--fatal-warnings".into(),
            "--no-undefined".into(),
            "--orphan-handling=error".into(),
            "-nostdlib".into(),
            "-static".into(),
            "-z".into(),
            "max-page-size=0x1000".into(),
            "-T".into(),
            source.join("vessel.ld").into_os_string(),
            "-o".into(),
            elf.as_os_str().into(),
            entry_object.as_os_str().into(),
            vessel_object.as_os_str().into(),
            sdk.join(pinned_runtime.0).into_os_string(),
        ],
        &output,
        "linker",
        0,
        120,
    )?;

    let symbols = listing(root, &elf)?;
    // Both launch profiles use the same header. Require the matching
    // entry so a normal peer can never be packaged as a serial client.
    let peer_symbol = if serial_peer {
        "anomalous_ny_vessel_serial_peer_entry"
    } else {
        "anomalous_ny_vessel_peer_entry"
    };
    let artifact = checked_artifact(
        native_layout,
        wrapper,
        image_bytes(root, &elf)?,
        peer_symbol,
        |name| symbol_u64_from_listing(&symbols, name),
    )?;
    write_wrapper(root, &output, &artifact)?;
    Ok(artifact)
}

fn checked_artifact(
    layout: vessel_layout,
    wrapper: PathBuf,
    image: Vec<u8>,
    peer_symbol: &str,
    symbol: impl Fn(&str) -> Result<u64, String>,
) -> Result<artifact, String> {
    let artifact = artifact {
        layout,
        object: wrapper,
        image,
        entry: symbol("anomalous_ny_vessel_entry")?,
        peer_entry: symbol(peer_symbol)?,
        failed: symbol("anomalous_ny_vessel_failed")?,
        console_return: symbol("anomalous_ny_vessel_console_return")?,
        input_return: symbol("anomalous_ny_vessel_input_return")?,
        yield_return: symbol("anomalous_ny_vessel_yield_return")?,
        exit_return: symbol("anomalous_ny_vessel_exit_return")?,
        fill_return: symbol("anomalous_ny_vessel_fill_return")?,
        declare_return: symbol("anomalous_ny_vessel_declare_return")?,
        send_return: symbol("anomalous_ny_vessel_send_return")?,
        receive_return: symbol("anomalous_ny_vessel_receive_return")?,
        mode_cell: symbol("anomalous_ny_vessel_mode")?,
    };
    check_layout(&artifact, symbol)?;
    Ok(artifact)
}

pub(super) fn checked_sdk(root: &Path) -> Result<PathBuf, String> {
    let sdk = fs::canonicalize(root.join("runtime")).map_err(|_| {
        "Ny runtime missing; refresh it with scripts/refresh-ny-runtime.sh before this opt-in proof"
    })?;
    if sha256(root, &sdk.join("manifest.json"))? != generation {
        return Err("Ny runtime generation/manifest differs from the vessel pin".into());
    }
    for (name, expected) in pinned_tools {
        let path = sdk.join(name);
        if !fs::symlink_metadata(&path)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_file()
            || sha256(root, &path)? != expected
        {
            return Err(format!("Ny pinned tool changed: {name}"));
        }
    }
    if sha256(root, &sdk.join(pinned_runtime.0))? != pinned_runtime.1 {
        return Err("Ny freestanding runtime archive differs from the vessel pin".into());
    }
    Ok(sdk)
}

fn check_matrix_response(nil: &Path) -> Result<(), String> {
    let edition =
        fs::read_to_string(nil).map_err(|error| format!("read mixed Ny/Matrix NIL: {error}"))?;
    let body = |header: &str| {
        edition
            .split_once(header)?
            .1
            .split_once("\nend function")
            .map(|(body, _)| body)
    };
    let reply = body("\nfunction anomalous__vessel_reply__reply(heard: text) -> text:\n")
        .ok_or("compiled vessel is missing the Matrix reply paragraph")?;
    if !reply
        .lines()
        .any(|line| line.split_whitespace().next() == Some("STR_CONCAT"))
    {
        return Err("compiled Matrix reply does not concatenate text".into());
    }
    let main = body("\nfunction main -> i64:\n").ok_or("compiled vessel is missing main")?;
    let mut calls = main.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        match words.next()? {
            "CALL" => words.next(),
            "INTEROP_CALL" if words.next() == Some("host") => words.next(),
            _ => None,
        }
    });
    if !calls.any(|symbol| symbol == "anomalous_rite_yield")
        || calls.next() != Some("anomalous__vessel_reply__reply")
        || calls.next() != Some("anomalous_rite_console_write")
    {
        return Err(
            "compiled vessel must call the Matrix reply after yield and before console write"
                .into(),
        );
    }
    Ok(())
}

pub(super) fn check_object_imports(
    root: &Path,
    object: &Path,
    expected: &[&str],
) -> Result<(), String> {
    let text = String::from_utf8(run_output_checked(
        root,
        "nm",
        [
            "--undefined-only".into(),
            "--format=posix".into(),
            object.as_os_str().to_owned(),
        ],
    )?)
    .map_err(|_| "Ny object symbols are not UTF-8")?;
    let mut imports: Vec<&str> = text
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    imports.sort_unstable();
    imports.dedup();
    if imports != expected {
        return Err(format!(
            "Ny vessel object imports {imports:?}, not the expected runtime ABI \
             {expected:?}"
        ));
    }
    Ok(())
}

fn check_layout(
    artifact: &artifact,
    symbol: impl Fn(&str) -> Result<u64, String>,
) -> Result<(), String> {
    let layout = artifact.layout;
    if artifact.entry != image_base {
        return Err("Ny vessel entry is not at the base of its code page".into());
    }
    if artifact.image.is_empty() || artifact.image.len() as u64 > layout.state - image_base {
        return Err("Ny vessel RX image does not fit its code extent".into());
    }
    for (name, address) in [
        ("failed", artifact.failed),
        ("peer_entry", artifact.peer_entry),
        ("console_return", artifact.console_return),
        ("input_return", artifact.input_return),
        ("yield_return", artifact.yield_return),
        ("exit_return", artifact.exit_return),
        ("fill_return", artifact.fill_return),
        ("declare_return", artifact.declare_return),
        ("send_return", artifact.send_return),
        ("receive_return", artifact.receive_return),
    ] {
        if !(image_base..image_base + artifact.image.len() as u64).contains(&address) {
            return Err(format!("Ny vessel {name} lies outside its code page"));
        }
    }
    // The mode cell is the one header address that is not code. It has to be
    // inside the first state page for every layout. The host writes it and
    // must not be able to reach the arena or mailbox through this header.
    if !(layout.state..layout.state + page_size).contains(&artifact.mode_cell)
        || !artifact.mode_cell.is_multiple_of(8)
    {
        return Err("Ny vessel mode cell lies outside its state page".into());
    }
    let state = symbol("anomalous_ny_vessel_state_start")?;
    let arena = symbol("anomalous_ny_vessel_arena_start")?;
    let arena_end = symbol("anomalous_ny_vessel_arena_end")?;
    if state != layout.state || arena != layout.arena || arena_end != layout.mailbox {
        return Err("Ny vessel writable layout differs from the mapped profile".into());
    }
    Ok(())
}

/// The bytes of the single RX segment, which are exactly what the kernel
/// copies into the vessel's code page.
fn image_bytes(root: &Path, elf: &Path) -> Result<Vec<u8>, String> {
    let text = String::from_utf8(run_output_checked(
        root,
        "readelf",
        ["-lW".into(), elf.as_os_str().to_owned()],
    )?)
    .map_err(|_| "Ny vessel segment listing is not UTF-8")?;
    let loads: Vec<Vec<String>> = text
        .lines()
        .filter(|line| line.trim_start().starts_with("LOAD"))
        .map(|line| line.split_whitespace().map(str::to_owned).collect())
        .collect();
    if loads.len() != 2 {
        return Err(format!(
            "Ny vessel must have exactly two load segments, found {}",
            loads.len()
        ));
    }
    let executable = loads
        .iter()
        .filter(|fields| fields.iter().any(|field| field == "E"))
        .collect::<Vec<_>>();
    if executable.len() != 1 {
        return Err("Ny vessel must have exactly one executable segment".into());
    }
    let bytes = fs::read(elf).map_err(|e| format!("read Ny vessel image: {e}"))?;
    let number = |value: &str| -> Result<u64, String> {
        u64::from_str_radix(value.trim_start_matches("0x"), 16)
            .map_err(|_| format!("Ny vessel segment field is not hexadecimal: {value}"))
    };
    let offset = number(&executable[0][1])?;
    let address = number(&executable[0][2])?;
    let length = number(&executable[0][4])?;
    if address != image_base {
        return Err("Ny vessel executable segment is not at the image base".into());
    }
    let start = usize::try_from(offset).map_err(|_| "Ny vessel segment offset is too large")?;
    let end = start
        .checked_add(usize::try_from(length).map_err(|_| "Ny vessel segment is too large")?)
        .filter(|end| *end <= bytes.len())
        .ok_or("Ny vessel segment lies outside its file")?;
    Ok(bytes[start..end].to_vec())
}

fn header_words(artifact: &artifact) -> [u64; header_bytes / 8] {
    // The header states the addresses the kernel cannot derive for itself. For
    // a fixture assembled into the kernel these come from linker symbols, but
    // a Ny vessel's code is produced by the toolchain, so the addresses the
    // dispatcher validates each gate return against have to travel with the
    // bytes. The kernel checks the magic and bounds every one of them.
    // The array's length is `header_bytes`, so the words written here and the
    // extent the kernel requires are one statement rather than two.
    [
        artifact.layout.magic,
        artifact.image.len() as u64,
        artifact.entry,
        artifact.peer_entry,
        artifact.console_return,
        artifact.input_return,
        artifact.yield_return,
        artifact.exit_return,
        artifact.failed,
        artifact.mode_cell,
        artifact.fill_return,
        artifact.declare_return,
        artifact.send_return,
        artifact.receive_return,
    ]
}

fn write_wrapper(root: &Path, output: &Path, artifact: &artifact) -> Result<(), String> {
    fs::write(output.join("vessel_rx.bin"), &artifact.image)
        .map_err(|e| format!("write Ny vessel image: {e}"))?;
    // An opaque carrier: the kernel link gains bytes and a few symbols, not a
    // second loader. Nothing here is executed in kernel context.
    let mut header = String::from(
        ".section .rodata.ny_vessel_header,\"a\",@progbits\n\
         .balign 16\n\
         .global x86_64_ny_vessel_header_start\n\
         .global x86_64_ny_vessel_header_end\n\
         x86_64_ny_vessel_header_start:\n",
    );
    for word in header_words(artifact) {
        header.push_str(&format!(".quad {word}\n"));
    }
    header.push_str("x86_64_ny_vessel_header_end:\n");
    fs::write(
        output.join("payload.S"),
        format!(
            "{header}\
             .section .rodata.ny_vessel,\"a\",@progbits\n\
             .balign 16\n\
             .global x86_64_ny_vessel_payload_start\n\
             .global x86_64_ny_vessel_payload_end\n\
             x86_64_ny_vessel_payload_start:\n\
             .incbin \"vessel_rx.bin\"\n\
             x86_64_ny_vessel_payload_end:\n\
             .section .note.GNU-stack,\"\",@progbits\n"
        ),
    )
    .map_err(|e| format!("write Ny vessel wrapper source: {e}"))?;
    run_stage(
        output,
        Path::new("as"),
        &[
            "--64".into(),
            "--fatal-warnings".into(),
            "-o".into(),
            "payload.o".into(),
            "payload.S".into(),
        ],
        output,
        "wrapper",
        0,
        120,
    )?;
    let _ = root;
    Ok(())
}

fn listing(root: &Path, elf: &Path) -> Result<String, String> {
    let undefined = run_output_checked(
        root,
        "nm",
        [
            "--undefined-only".into(),
            "--format=posix".into(),
            elf.as_os_str().to_owned(),
        ],
    )?;
    if !undefined.iter().all(u8::is_ascii_whitespace) {
        return Err("Ny vessel has unresolved symbols".into());
    }
    String::from_utf8(run_output_checked(
        root,
        "nm",
        [
            "--defined-only".into(),
            "--format=posix".into(),
            elf.as_os_str().to_owned(),
        ],
    )?)
    .map_err(|_| "Ny vessel symbols are not UTF-8".into())
}

pub(super) fn sha256(root: &Path, path: &Path) -> Result<String, String> {
    let output = run_output_checked(root, "sha256sum", [path.as_os_str().to_owned()])?;
    let text = String::from_utf8(output).map_err(|_| "sha256sum output is not UTF-8")?;
    let value = text
        .split_whitespace()
        .next()
        .ok_or("sha256sum omitted hash")?;
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("sha256sum hash malformed".into());
    }
    Ok(value.to_owned())
}

pub(super) fn run_stage(
    directory: &Path,
    program: &Path,
    arguments: &[std::ffi::OsString],
    output: &Path,
    label: &str,
    expected_status: i32,
    timeout_seconds: u64,
) -> Result<(), String> {
    let mut command = std::process::Command::new("timeout");
    command.current_dir(directory);
    command.arg(format!("{timeout_seconds}"));
    command.arg(program);
    command.args(arguments);
    let result = command
        .output()
        .map_err(|e| format!("run Ny vessel {label}: {e}"))?;
    fs::write(output.join(format!("{label}.stdout")), &result.stdout)
        .map_err(|e| format!("record Ny vessel {label} output: {e}"))?;
    fs::write(output.join(format!("{label}.stderr")), &result.stderr)
        .map_err(|e| format!("record Ny vessel {label} diagnostics: {e}"))?;
    if result.status.code() != Some(expected_status) {
        return Err(format!(
            "Ny vessel {label} stage returned {:?}, expected {expected_status}",
            result.status.code()
        ));
    }
    Ok(())
}

/// Check both the linked labels and the stripped kernel. The normal build
/// needs neither an SDK nor the publisher file to recognize the test inputs.
pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    if [
        "ny_vessel_test",
        "ny_peer_plan",
        "x86_64_ny_vessel_",
        "x86_64_console_catalog_",
        "x86_64_enter_ny_vessel_",
        "x86_64_ny_plan_",
        "x86_64_ny_key_",
        "ny_vessel_layout",
    ]
    .iter()
    .any(|name| symbols.contains(name))
    {
        return Err("normal kernel contains a Ny vessel test symbol".into());
    }
    for marker in [
        &native_layout.magic.to_le_bytes()[..],
        &large_layout.magic.to_le_bytes()[..],
        &expanded_layout.magic.to_le_bytes()[..],
        expected_first_message,
        b"kernel.ny_vessel.",
        b"kernel.console_loader.",
        b"console_input_recipient",
        b"kernel.console_vessel.",
        b"ny_plan_policy_mismatch",
        b"ny_plan_selection_",
        b"ny_vessel_handoff_state_invalid",
        b"ny_vessel_rollback_state_invalid",
        b"ny_vessel_console_commit_changed",
        b"ny_vessel_console_rejection_failed",
        b"ny_vessel_stream_",
        b"ny_vessel_short_write_",
        b"ny_vessel_peer_live_required",
        b"ny_vessel_peer_input_early",
    ] {
        if count_subslice(bytes, marker) != 0 {
            return Err("normal kernel contains Ny vessel test data".into());
        }
    }
    // A detached PE or planner can lack the native wrapper and its labels.
    // Require the combination so a single API name in prose is harmless.
    if [
        b"KERNEL32.dll\0".as_slice(),
        b"SetConsoleMode\0",
        b"GetStdHandle\0",
    ]
    .iter()
    .all(|name| count_subslice(bytes, name) != 0)
    {
        return Err("normal kernel contains the Windows test import set".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_image_excludes_native_and_planned_vessel_artifacts() {
        verify_absent("kernel_main T 100000 10\n", b"GetStdHandle\0").unwrap();
        for symbol in [
            "x86_64_enter_ny_vessel_task",
            "x86_64_ny_vessel_header_start",
            "x86_64_console_catalog_start",
            "x86_64_ny_plan_input_end",
            "x86_64_ny_plan_code_start",
            "x86_64_ny_plan_exit",
            "x86_64_ny_key_digest",
            "ny_vessel_layout",
            "ny_peer_plan",
            "ny_vessel_test",
        ] {
            assert!(verify_absent(&format!("{symbol} R 120000 8\n"), b"").is_err());
        }
        for marker in [
            &native_layout.magic.to_le_bytes()[..],
            &large_layout.magic.to_le_bytes()[..],
            &expanded_layout.magic.to_le_bytes()[..],
            expected_first_message,
            b"kernel.ny_vessel.image.prepared",
            b"kernel.console_loader.accepted",
            b"console_input_recipient",
            b"kernel.console_vessel.exited",
            b"ny_plan_policy_mismatch",
            b"ny_plan_selection_invalid",
            b"ny_plan_selection_early",
            b"ny_vessel_handoff_state_invalid",
            b"ny_vessel_rollback_state_invalid",
            b"kernel.ny_vessel.next",
            b"kernel.ny_vessel.retry",
            b"kernel.ny_vessel.image.refused",
            b"kernel.ny_vessel.peer.failed",
            b"kernel.ny_vessel.peer.write_failed",
            b"kernel.ny_vessel.peer.write_short",
            b"kernel.ny_vessel.peer.stream",
            b"kernel.ny_vessel.peer.stream_closed",
            b"ny_vessel_stream_invalid",
            b"ny_vessel_short_write_prefix_invalid",
            b"ny_vessel_short_write_length_invalid",
            b"ny_vessel_console_rejection_failed",
            b"ny_vessel_console_commit_changed",
            b"ny_vessel_peer_live_required",
            b"ny_vessel_peer_input_early",
            b"xxSetConsoleMode\0yyGetStdHandle\0zzKERNEL32.dll\0",
        ] {
            assert!(verify_absent("", marker).is_err());
        }
    }
}
