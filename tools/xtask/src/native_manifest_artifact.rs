//! Host packaging for the native manifest and interpreter proof vessels.
//! Both use sealed package delivery and carry independent inspected payloads.
use super::*;
use elf_application_artifact::{
    build_vessel, build_vessel_with_stack_metadata, inspect_native_manifest_vessel, retain_vessel,
};

const prefix: &str = "anomalous_native_manifest_loader";
const image_base: u64 = 0x400000;
const startup_address: u64 = 0x801000;
/// An `ANPG` descriptor, twice the native application's 128.
const startup_length: u64 = 256;
/// Independent five-page bound for the measured 18,874-byte loader.
/// Existing native application and program limits remain separate.
const code_page_bytes: usize = 20480;
const default_stack_bytes: u64 = 32 * 1024;

#[derive(Clone, Copy)]
struct artifact_profile {
    directory: &'static str,
    tag: &'static str,
    symbol_prefix: &'static str,
    section: &'static str,
    code_limit: usize,
    arena_bytes: u64,
    stack_bytes: u64,
    vessel_feature: Option<&'static str>,
}

const manifest_profile: artifact_profile = artifact_profile {
    directory: "native-manifest",
    tag: "native_manifest_v1",
    symbol_prefix: "x86_64_native_manifest",
    section: ".rodata.native_manifest",
    code_limit: code_page_bytes,
    arena_bytes: 128 * 1024,
    stack_bytes: default_stack_bytes,
    vessel_feature: None,
};

const execution_profile: artifact_profile = artifact_profile {
    directory: "native-execution",
    tag: "native_execution_v1",
    symbol_prefix: "x86_64_native_execution",
    section: ".rodata.native_execution",
    code_limit: 8 * 4096,
    arena_bytes: 128 * 1024,
    stack_bytes: default_stack_bytes,
    vessel_feature: Some("native_execution"),
};

const setup_profile: artifact_profile = artifact_profile {
    directory: "native-setup",
    tag: "native_setup_v1",
    symbol_prefix: "x86_64_native_setup",
    section: ".rodata.native_setup",
    code_limit: 36 * 4096,
    arena_bytes: 320 * 4096,
    stack_bytes: 256 * 4096,
    vessel_feature: Some("native_setup"),
};

const mixed_profile: artifact_profile = artifact_profile {
    directory: "native-mixed",
    tag: "native_mixed_v1",
    symbol_prefix: "x86_64_native_mixed",
    section: ".rodata.native_mixed",
    code_limit: native_mixed_smoke::code_pages as usize * 4096,
    arena_bytes: native_mixed_smoke::arena_bytes,
    stack_bytes: native_mixed_smoke::stack_bytes,
    vessel_feature: Some("native_mixed"),
};

const setup_state_profile: artifact_profile = artifact_profile {
    directory: "native-setup-state",
    tag: "native_setup_state_v1",
    symbol_prefix: "x86_64_native_setup_state",
    section: ".rodata.native_setup_state",
    code_limit: 36 * 4096,
    arena_bytes: 320 * 4096,
    stack_bytes: 256 * 4096,
    vessel_feature: Some("native_setup_state"),
};

const setup_completion_profile: artifact_profile = artifact_profile {
    directory: "native-setup-completion",
    tag: "native_setup_completion_v1",
    symbol_prefix: "x86_64_native_setup_completion",
    section: ".rodata.native_setup_completion",
    code_limit: 39 * 4096,
    arena_bytes: 320 * 4096,
    stack_bytes: 256 * 4096,
    vessel_feature: Some("native_setup_completion"),
};

const setup_bridge_profile: artifact_profile = artifact_profile {
    directory: "native-setup-bridge",
    tag: "native_setup_bridge_v1",
    symbol_prefix: "x86_64_native_setup_bridge",
    section: ".rodata.native_setup_bridge",
    code_limit: 37 * 4096,
    arena_bytes: 320 * 4096,
    stack_bytes: 256 * 4096,
    vessel_feature: Some("native_setup_bridge"),
};

const baseline_profile: artifact_profile = artifact_profile {
    directory: "native-renderer-baseline",
    tag: "native_renderer_baseline_v1",
    symbol_prefix: "x86_64_native_renderer_baseline",
    section: ".rodata.native_renderer_baseline",
    code_limit: native_setup_bridge_smoke::baseline::code_pages as usize * 4096,
    arena_bytes: 480 * 4096,
    stack_bytes: 320 * 4096,
    vessel_feature: Some("native_renderer_baseline"),
};

const persistence_profile: artifact_profile = artifact_profile {
    directory: "native-renderer-persistence",
    tag: "native_renderer_persistence_v1",
    symbol_prefix: "x86_64_native_renderer_persistence",
    section: ".rodata.native_renderer_persistence",
    code_limit: native_setup_bridge_smoke::persistence::code_pages as usize * 4096,
    arena_bytes: 320 * 4096,
    stack_bytes: 256 * 4096,
    vessel_feature: Some("native_renderer_persistence"),
};

const conversation_profile: artifact_profile = artifact_profile {
    directory: "native-renderer-conversation",
    tag: "native_renderer_conversation_v1",
    symbol_prefix: "x86_64_native_renderer_conversation",
    section: ".rodata.native_renderer_conversation",
    code_limit: native_setup_bridge_smoke::conversation::code_pages as usize * 4096,
    arena_bytes: 320 * 4096,
    stack_bytes: 256 * 4096,
    vessel_feature: Some("native_renderer_conversation"),
};

const sidebar_profile: artifact_profile = artifact_profile {
    directory: "native-renderer-sidebar",
    tag: "native_renderer_sidebar_v1",
    symbol_prefix: "x86_64_native_renderer_sidebar",
    section: ".rodata.native_renderer_sidebar",
    code_limit: native_setup_bridge_smoke::sidebar::code_pages as usize * 4096,
    arena_bytes: 320 * 4096,
    stack_bytes: 256 * 4096,
    vessel_feature: Some("native_renderer_sidebar"),
};

const desktop_profile: artifact_profile = artifact_profile {
    directory: "native-renderer-desktop",
    tag: "native_renderer_desktop_v1",
    symbol_prefix: "x86_64_native_renderer_desktop",
    section: ".rodata.native_renderer_desktop",
    code_limit: native_setup_bridge_smoke::desktop::code_pages as usize * 4096,
    arena_bytes: 320 * 4096,
    stack_bytes: 256 * 4096,
    vessel_feature: Some("native_renderer_desktop"),
};

const preferences_profile: artifact_profile = artifact_profile {
    directory: "native-renderer-preferences",
    tag: "native_renderer_preferences_v1",
    symbol_prefix: "x86_64_native_renderer_preferences",
    section: ".rodata.native_renderer_preferences",
    code_limit: native_setup_bridge_smoke::preferences::code_pages as usize * 4096,
    arena_bytes: 320 * 4096,
    stack_bytes: 256 * 4096,
    vessel_feature: Some("native_renderer_preferences"),
};

const startup_entry: [u8; 10] = [0xfc, 0x48, 0xc7, 0xc0, 0, 0, 0, 0, 0xcd, 0xf4];
const transport_entry: [u8; 29] = [
    0x53, 0x48, 0x89, 0xfb, 0x48, 0x8b, 0x03, 0x48, 0x8b, 0x7b, 0x08, 0x48, 0x8b, 0x73, 0x10, 0x48,
    0x8b, 0x53, 0x18, 0x48, 0x8b, 0x4b, 0x20, 0x4c, 0x8b, 0x43, 0x28, 0xcd, 0xf4,
];
const transport_return: [u8; 14] = [
    0x48, 0x89, 0x43, 0x30, 0x48, 0x89, 0x4b, 0x38, 0x48, 0x89, 0x53, 0x40, 0x5b, 0xc3,
];

/// Require one exact symbol; a duplicate or differently typed alias cannot
/// silently win merely by appearing earlier in a tool's symbol listing.
fn exact_symbol(symbols: &str, name: &str, kind: char) -> Result<u64, String> {
    let matches = symbols
        .lines()
        .filter_map(|line| {
            let words = line.split_whitespace().collect::<Vec<_>>();
            (words.first() == Some(&name)).then_some(words)
        })
        .collect::<Vec<_>>();
    if matches.len() != 1
        || !matches!(matches[0].len(), 3 | 4)
        || matches[0][1].as_bytes() != [kind as u8]
        || (matches[0].len() == 4 && u64::from_str_radix(matches[0][3], 16).is_err())
    {
        return Err(format!(
            "program symbol {name} missing, duplicated or mistyped"
        ));
    }
    u64::from_str_radix(matches[0][2], 16)
        .map_err(|_| format!("program symbol {name} address invalid"))
}

fn expect_symbol(symbols: &str, name: &str, kind: char, expected: u64) -> Result<(), String> {
    if exact_symbol(symbols, name, kind)? != expected {
        return Err(format!("program symbol {name} address changed"));
    }
    Ok(())
}

fn instruction_bytes(
    image: &[u8],
    text_end: u64,
    address: u64,
    length: usize,
) -> Result<&[u8], String> {
    let end = address
        .checked_add(length as u64)
        .ok_or("program instruction extent overflow")?;
    let offset = address
        .checked_sub(image_base)
        .ok_or("program instruction below text")?;
    if end > text_end {
        return Err("program instruction escaped initialized text".into());
    }
    let offset = usize::try_from(offset).map_err(|_| "program instruction offset overflow")?;
    image
        .get(
            offset
                ..offset
                    .checked_add(length)
                    .ok_or("program instruction index overflow")?,
        )
        .ok_or_else(|| "program instruction escaped payload".into())
}

/// The general vessel inspector admits the ELF and the complete CPU
/// instruction profile first. These additional checks bind the specific
/// startup gate, the transport stub and the descriptor region to the symbols
/// the kernel profile relies on.
fn inspect_client_contract(
    symbols: &str,
    image: &[u8],
    text_address: u64,
    text_size: u64,
    rw: &[u8],
    rw_memory_size: u64,
    code_limit: usize,
) -> Result<u64, String> {
    let text_end = text_address
        .checked_add(text_size)
        .ok_or("program text overflow")?;
    if text_address != image_base || text_size == 0 || text_size > image.len() as u64 {
        return Err("program initialized text geometry changed".into());
    }
    if image.len() > code_limit {
        return Err(format!(
            "program image is {} bytes and exceeds its {code_limit}-byte code profile",
            image.len()
        ));
    }
    let symbol = |suffix: &str, kind| exact_symbol(symbols, &format!("{prefix}_{suffix}"), kind);
    if symbol("entry", 'T')? != image_base
        || symbol("startup_return", 'T')? != image_base + startup_entry.len() as u64
        || instruction_bytes(image, text_end, image_base, startup_entry.len())? != startup_entry
    {
        return Err("program startup register-preserving gate changed".into());
    }
    let returned = symbol("startup_return", 'T')?;
    let continuation = instruction_bytes(image, text_end, returned, 7)?;
    let displacement = i32::from_le_bytes(continuation[1..5].try_into().unwrap());
    let run = symbol("run", 'T')?;
    if continuation[0] != 0xe8
        || continuation[5..] != [0x0f, 0x0b]
        || returned
            .checked_add(5)
            .and_then(|next| next.checked_add_signed(i64::from(displacement)))
            != Some(run)
    {
        return Err("program startup continuation does not call the exact Rust entry".into());
    }
    instruction_bytes(image, text_end, run, 1)?;
    let call = symbol("call", 'T')?;
    let syscall_return = symbol("syscall_return", 'T')?;
    if call.checked_add(transport_entry.len() as u64) != Some(syscall_return)
        || instruction_bytes(image, text_end, call, transport_entry.len())? != transport_entry
        || instruction_bytes(image, text_end, syscall_return, transport_return.len())?
            != transport_return
    {
        return Err("program native transport register contract changed".into());
    }
    // One fault marker and only one. The program vessel arms no guard or NX
    // probe: an unarmed fault is a failed proof, so there is no instruction
    // here that is expected to fault and none to bind.
    let fault = symbol("fault_instruction", 'T')?;
    if instruction_bytes(image, text_end, fault, 2)? != [0x0f, 0x0b] {
        return Err("program fault marker is not an exact UD2".into());
    }
    for suffix in ["startup", "descriptor_start"] {
        if symbol(suffix, 'D')? != startup_address {
            return Err("program startup address changed".into());
        }
    }
    if symbol("descriptor_end", 'D')? != startup_address + startup_length
        || rw.len() < (4096 + startup_length) as usize
        || rw_memory_size < rw.len() as u64
        || rw_memory_size > 8192
        || rw.iter().any(|byte| *byte != 0)
    {
        return Err("program startup storage or zeroed RW profile changed".into());
    }
    Ok(fault)
}

pub(super) struct artifact {
    pub(super) object: PathBuf,
    image: Vec<u8>,
    fault: u64,
    profile: artifact_profile,
}

pub(super) fn package_image(root: &Path, build: &Path) -> Result<artifact, String> {
    package_profile(root, build, manifest_profile)
}

pub(super) fn package_execution_image(root: &Path, build: &Path) -> Result<artifact, String> {
    package_profile(root, build, execution_profile)
}

pub(super) fn package_setup_image(root: &Path, build: &Path) -> Result<artifact, String> {
    package_profile(root, build, setup_profile)
}

pub(super) fn package_mixed_image(root: &Path, build: &Path) -> Result<artifact, String> {
    package_profile(root, build, mixed_profile)
}

pub(super) fn package_setup_state_image(root: &Path, build: &Path) -> Result<artifact, String> {
    package_profile(root, build, setup_state_profile)
}

pub(super) fn package_setup_completion_image(
    root: &Path,
    build: &Path,
) -> Result<artifact, String> {
    package_profile(root, build, setup_completion_profile)
}

pub(super) fn package_renderer_baseline_image(
    root: &Path,
    build: &Path,
) -> Result<artifact, String> {
    package_profile(root, build, baseline_profile)
}

pub(super) fn package_renderer_persistence_image(
    root: &Path,
    build: &Path,
) -> Result<artifact, String> {
    package_profile(root, build, persistence_profile)
}

pub(super) fn package_renderer_conversation_image(
    root: &Path,
    build: &Path,
) -> Result<artifact, String> {
    package_profile(root, build, conversation_profile)
}

pub(super) fn package_renderer_sidebar_image(
    root: &Path,
    build: &Path,
) -> Result<artifact, String> {
    package_profile(root, build, sidebar_profile)
}

pub(super) fn package_renderer_desktop_image(
    root: &Path,
    build: &Path,
) -> Result<artifact, String> {
    package_profile(root, build, desktop_profile)
}

pub(super) fn package_renderer_preferences_image(
    root: &Path,
    build: &Path,
) -> Result<artifact, String> {
    package_profile(root, build, preferences_profile)
}

pub(super) fn package_setup_bridge_image(root: &Path, build: &Path) -> Result<artifact, String> {
    package_profile(root, build, setup_bridge_profile)
}

fn package_profile(
    root: &Path,
    build: &Path,
    profile: artifact_profile,
) -> Result<artifact, String> {
    let output = build.join(profile.directory);
    fs::create_dir_all(&output).map_err(|e| format!("create program artifact directory: {e}"))?;
    let output = fs::canonicalize(output).map_err(|e| e.to_string())?;
    for name in ["qualification.txt", "client.elf", "payload.o", "manifest.o"] {
        remove_optional_file(&output.join(name))?;
    }
    let package = "anomalous-native-manifest-loader";
    if let Some(feature) = profile.vessel_feature {
        build_vessel_with_stack_metadata(root, package, feature)?;
    } else {
        build_vessel(root, package, None, None)?;
    }
    let path = retain_vessel(root, &output, package, "client.elf")?;
    let client = inspect_native_manifest_vessel(root, &path, profile.code_limit as u64)?;
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    let elf = parse_elf64(&bytes)?;
    let symbols = native_application_artifact::listing(root, &path)?;
    let text = elf
        .section_headers
        .iter()
        .find(|s| s.name == ".text")
        .ok_or("program text missing")?;
    let fault = inspect_client_contract(
        &symbols,
        &client.rx,
        text.address,
        text.size,
        &client.rw,
        client.headers[1].memory_size,
        profile.code_limit,
    )?;
    if fault != client.fault {
        return Err("program generic and specific fault markers disagree".into());
    }
    fs::write(output.join("client_rx.bin"), &client.rx).map_err(|e| e.to_string())?;
    let symbol = profile.symbol_prefix;
    let section = profile.section;
    let assembly = format!(
        ".section {section},\"a\",@progbits\n.balign 16\n.global {symbol}_payload_start\n.global {symbol}_payload_end\n{symbol}_payload_start:\n.incbin \"client_rx.bin\"\n{symbol}_payload_end:\n.global {symbol}_user_fault_instruction\n.set {symbol}_user_fault_instruction, 0x{fault:x}\n.section .note.GNU-stack,\"\",@progbits\n"
    );
    fs::write(output.join("payload.S"), assembly).map_err(|e| e.to_string())?;
    run_checked(
        &output,
        "as",
        [
            "--64".into(),
            "--fatal-warnings".into(),
            "-o".into(),
            "manifest.o".into(),
            "payload.S".into(),
        ],
    )?;
    run_checked(
        &output,
        "ld",
        [
            "-r".into(),
            "--build-id=none".into(),
            "-o".into(),
            "payload.o".into(),
            "manifest.o".into(),
        ],
    )?;
    let artifact = artifact {
        object: output.join("payload.o"),
        image: client.rx,
        fault,
        profile,
    };
    inspect_wrapper(root, &artifact)?;
    let mut receipt = format!(
        "profile={}\nentry=0x400000\nstartup=0x801000\nstartup_bytes=256\ncode_pages={}\ncode_limit_bytes={}\narena_bytes={}\nstack_bytes={}\nrx_bytes={}\nrw_bytes={}\n",
        profile.tag,
        profile.code_limit / 4096,
        profile.code_limit,
        profile.arena_bytes,
        profile.stack_bytes,
        artifact.image.len(),
        client.headers[1].memory_size,
    );
    if profile.vessel_feature.is_some() {
        append_stack_metadata(
            &elf,
            &bytes,
            text.address,
            text.size,
            profile.stack_bytes,
            &mut receipt,
        )?;
    }
    for name in ["client.elf", "client_rx.bin", "manifest.o", "payload.o"] {
        let hash = run_output_checked(root, "sha256sum", [output.join(name).into_os_string()])?;
        receipt.push_str(&String::from_utf8(hash).map_err(|_| "program hash is not UTF8")?);
    }
    fs::write(output.join("qualification.txt"), receipt).map_err(|e| e.to_string())?;
    Ok(artifact)
}

fn append_stack_metadata(
    elf: &parsed_elf64,
    file: &[u8],
    text_address: u64,
    text_size: u64,
    stack_bytes: u64,
    receipt: &mut String,
) -> Result<(), String> {
    let mut sections = elf
        .section_headers
        .iter()
        .filter(|s| s.name == ".stack_sizes");
    let section = sections
        .next()
        .ok_or("interpreter stack size metadata missing")?;
    if sections.next().is_some() || section.flags & 2 != 0 || section.kind != 1 {
        return Err("interpreter stack size metadata must be unique and nonallocated".into());
    }
    let mut bytes = native_application_artifact::section_bytes(file, section)?;
    let text_end = text_address
        .checked_add(text_size)
        .ok_or("interpreter text overflow")?;
    let mut frames = std::collections::BTreeSet::new();
    let mut largest = 0;
    let mut total = 0u64;
    while !bytes.is_empty() {
        let Some((address_bytes, rest)) = bytes.split_first_chunk::<8>() else {
            return Err("truncated interpreter stack size address".into());
        };
        let address = u64::from_le_bytes(*address_bytes);
        if !(text_address..text_end).contains(&address) || !frames.insert(address) {
            return Err("interpreter stack metadata has a duplicate or non-text address".into());
        }
        let (frame, remaining) = stack_frame_size(rest, stack_bytes)?;
        largest = largest.max(frame);
        total = total
            .checked_add(frame + 8)
            .ok_or("interpreter stack total overflow")?;
        bytes = remaining;
    }
    if frames.is_empty() {
        return Err("interpreter stack size metadata is empty".into());
    }
    // The sum includes one return address per recorded frame. Record it
    // separately from the mapped bound and the guest's observed stack usage.
    if largest >= stack_bytes {
        return Err(format!(
            "interpreter has a {largest}-byte frame in a {stack_bytes}-byte stack"
        ));
    }
    receipt.push_str(&format!(
        "stack_record_count={}\nstack_largest_frame_bytes={largest}\nstack_record_sum_with_returns={total}\n",
        frames.len(),
    ));
    Ok(())
}

fn stack_frame_size(bytes: &[u8], stack_bytes: u64) -> Result<(u64, &[u8]), String> {
    let mut value = 0u64;
    for (index, &byte) in bytes.iter().take(3).enumerate() {
        value |= u64::from(byte & 0x7f) << (index * 7);
        if byte & 0x80 == 0 && (index == 0 || byte != 0) && value <= stack_bytes {
            return Ok((value, &bytes[index + 1..]));
        }
        if byte & 0x80 == 0 {
            break;
        }
    }
    Err("invalid interpreter stack size entry".into())
}

fn inspect_wrapper(root: &Path, artifact: &artifact) -> Result<(), String> {
    let bytes = fs::read(&artifact.object).map_err(|e| e.to_string())?;
    let elf = parse_elf64(&bytes)?;
    let sections = elf
        .section_headers
        .iter()
        .filter(|s| s.flags & 2 != 0 && s.size != 0)
        .collect::<Vec<_>>();
    if elf.kind != 1
        || elf.machine != 62
        || elf.entry != 0
        || !elf.program_headers.is_empty()
        || elf.section_headers.iter().any(|s| matches!(s.kind, 4 | 9))
        || sections.len() != 1
    {
        return Err(
            "program wrapper must contain exactly one readonly relocation-free payload".into(),
        );
    }
    for section in sections {
        if section.kind != 1 || section.flags != 2 || section.address != 0 {
            return Err("program wrapper payload permissions changed".into());
        }
        if section.name != artifact.profile.section {
            return Err("program wrapper contains undeclared bytes".into());
        }
        if native_application_artifact::section_bytes(&bytes, section)? != artifact.image {
            return Err("program wrapper changed inspected source bytes".into());
        }
    }
    let notes = elf
        .section_headers
        .iter()
        .filter(|s| s.name == ".note.GNU-stack")
        .collect::<Vec<_>>();
    if notes.len() != 1 || notes[0].kind != 1 || notes[0].flags != 0 || notes[0].size != 0 {
        return Err("program wrapper lost nonexecutable stack declaration".into());
    }
    check_symbols(
        &native_application_artifact::listing(root, &artifact.object)?,
        artifact,
        0,
    )
}

fn check_symbols(symbols: &str, artifact: &artifact, start: u64) -> Result<(), String> {
    inspect_wrapper_symbols(
        symbols,
        artifact.image.len(),
        artifact.fault,
        start,
        artifact.profile,
    )
}

fn inspect_wrapper_symbols(
    symbols: &str,
    image_length: usize,
    fault: u64,
    start: u64,
    profile: artifact_profile,
) -> Result<(), String> {
    let symbol = profile.symbol_prefix;
    let expected = [
        (format!("{symbol}_payload_start"), start, 'R'),
        (
            format!("{symbol}_payload_end"),
            start
                .checked_add(image_length as u64)
                .ok_or("program payload overflow")?,
            'R',
        ),
        (format!("{symbol}_user_fault_instruction"), fault, 'A'),
    ];
    for (name, value, kind) in &expected {
        expect_symbol(symbols, name, *kind, *value)?;
    }
    for name in symbols
        .lines()
        .filter_map(|line| line.split_whitespace().next())
    {
        if (name.starts_with("x86_64_native_manifest_")
            || name.starts_with("x86_64_native_execution_")
            || name.starts_with("x86_64_native_setup_"))
            && !expected.iter().any(|entry| entry.0 == name)
        {
            return Err("program wrapper exports an undeclared alias".into());
        }
    }
    Ok(())
}

pub(super) fn inspect_linked(
    root: &Path,
    kernel: &Path,
    artifact: &artifact,
) -> Result<(), String> {
    let bytes = fs::read(kernel).map_err(|e| e.to_string())?;
    let elf = parse_elf64(&bytes)?;
    let symbols = native_application_artifact::listing(root, kernel)?;
    let start = exact_symbol(
        &symbols,
        &format!("{}_payload_start", artifact.profile.symbol_prefix),
        'R',
    )?;
    check_symbols(&symbols, artifact, start)?;
    let end = start
        .checked_add(artifact.image.len() as u64)
        .ok_or("program linked overflow")?;
    let sections = elf
        .section_headers
        .iter()
        .filter(|s| {
            s.flags & 2 != 0
                && s.address < end
                && s.address.checked_add(s.size).is_none_or(|v| start < v)
        })
        .collect::<Vec<_>>();
    let loads = elf
        .program_headers
        .iter()
        .copied()
        .filter(|s| {
            s.kind == 1
                && s.virtual_address < end
                && s.virtual_address
                    .checked_add(s.memory_size)
                    .is_none_or(|v| start < v)
        })
        .collect::<Vec<_>>();
    if start < symbol_u64_from_listing(&symbols, "kernel_rodata_start")?
        || end > symbol_u64_from_listing(&symbols, "kernel_rodata_end")?
        || sections.len() != 1
        || sections[0].kind != 1
        || sections[0].flags != 2
        || start < sections[0].address
        || sections[0]
            .address
            .checked_add(sections[0].size)
            .is_none_or(|v| end > v)
        || loads.len() != 1
        || loads[0].flags != 5
        || elf_virtual_bytes(&bytes, loads[0], start, artifact.image.len())? != artifact.image
        || count_subslice(&bytes, &artifact.image) != 1
    {
        return Err("program linked payload changed or lost unique readonly backing".into());
    }
    Ok(())
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    for marker in [
        "native_manifest_test",
        "kernel.native_manifest_test",
        "x86_64_native_manifest",
        "x86_64_native_execution",
        "x86_64_native_setup",
        "ANXRPT01",
        "anomalous_native_manifest_loader",
    ] {
        if symbols.contains(marker) || bytes.windows(marker.len()).any(|w| w == marker.as_bytes()) {
            return Err("normal image retains program launch proof".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Vec<u8>, String, Vec<u8>) {
        let mut image = vec![0x90; 128];
        // Independent byte witness for the five-input register gate and its
        // three exact output fields. R8 carries the edition's read offset.
        image[..17].copy_from_slice(&[
            0xfc, 0x48, 0xc7, 0xc0, 0, 0, 0, 0, 0xcd, 0xf4, 0xe8, 81, 0, 0, 0, 0x0f, 0x0b,
        ]);
        image[32..75].copy_from_slice(&[
            0x53, 0x48, 0x89, 0xfb, 0x48, 0x8b, 0x03, 0x48, 0x8b, 0x7b, 0x08, 0x48, 0x8b, 0x73,
            0x10, 0x48, 0x8b, 0x53, 0x18, 0x48, 0x8b, 0x4b, 0x20, 0x4c, 0x8b, 0x43, 0x28, 0xcd,
            0xf4, 0x48, 0x89, 0x43, 0x30, 0x48, 0x89, 0x4b, 0x38, 0x48, 0x89, 0x53, 0x40, 0x5b,
            0xc3,
        ]);
        image[80..82].copy_from_slice(&[0x0f, 0x0b]);
        image[96] = 0xc3;
        let symbols = [
            ("entry", 0x400000, 'T'),
            ("startup_return", 0x40000a, 'T'),
            ("run", 0x400060, 'T'),
            ("call", 0x400020, 'T'),
            ("syscall_return", 0x40003d, 'T'),
            ("fault_instruction", 0x400050, 'T'),
            ("startup", 0x801000, 'D'),
            ("descriptor_start", 0x801000, 'D'),
            ("descriptor_end", 0x801100, 'D'),
        ]
        .into_iter()
        .map(|(suffix, address, kind)| format!("{prefix}_{suffix} {kind} {address:x}\n"))
        .collect();
        (image, symbols, vec![0; 4352])
    }

    #[test]
    fn edition_offset_and_exact_receipt_stores_are_required() {
        let (image, symbols, rw) = fixture();
        assert_eq!(
            inspect_client_contract(&symbols, &image, 0x400000, 128, &rw, 4352, code_page_bytes),
            Ok(0x400050)
        );
        for offset in 32..75 {
            let mut changed = image.clone();
            changed[offset] ^= 1;
            assert!(
                inspect_client_contract(
                    &symbols,
                    &changed,
                    0x400000,
                    128,
                    &rw,
                    4352,
                    code_page_bytes
                )
                .is_err(),
                "accepted changed transport byte {offset}"
            );
        }
        let old_return = symbols.replace("syscall_return T 40003d", "syscall_return T 400039");
        assert!(
            inspect_client_contract(
                &old_return,
                &image,
                0x400000,
                128,
                &rw,
                4352,
                code_page_bytes
            )
            .is_err()
        );
    }

    #[test]
    fn manifest_transport_keeps_an_explicit_bound_and_original_descriptor() {
        let (mut image, symbols, rw) = fixture();
        image.resize(20480, 0x90);
        assert!(
            inspect_client_contract(&symbols, &image, 0x400000, 128, &rw, 4352, code_page_bytes)
                .is_ok()
        );
        image.push(0);
        assert!(
            inspect_client_contract(&symbols, &image, 0x400000, 128, &rw, 4352, code_page_bytes)
                .is_err()
        );
        image.truncate(128);
        let widened = symbols.replace("descriptor_end D 801100", "descriptor_end D 801200");
        assert!(
            inspect_client_contract(&widened, &image, 0x400000, 128, &rw, 4352, code_page_bytes)
                .is_err()
        );
    }

    #[test]
    fn manifest_startup_and_continuation_require_exact_bytes_and_symbols() {
        let (image, symbols, rw) = fixture();
        for offset in 0..17 {
            let mut changed = image.clone();
            changed[offset] ^= 1;
            assert!(
                inspect_client_contract(
                    &symbols,
                    &changed,
                    0x400000,
                    128,
                    &rw,
                    4352,
                    code_page_bytes
                )
                .is_err()
            );
        }
        for (old, new) in [
            ("entry T 400000", "entry D 400000"),
            ("run T 400060", "run T 400061"),
            ("startup D 801000", "startup D 801001"),
            ("fault_instruction T 400050", "fault_instruction T 400051"),
        ] {
            assert!(
                inspect_client_contract(
                    &symbols.replace(old, new),
                    &image,
                    0x400000,
                    128,
                    &rw,
                    4352,
                    code_page_bytes
                )
                .is_err()
            );
        }
        let duplicate = symbols.clone() + "anomalous_native_manifest_loader_entry T 400000\n";
        assert!(
            inspect_client_contract(
                &duplicate,
                &image,
                0x400000,
                128,
                &rw,
                4352,
                code_page_bytes
            )
            .is_err()
        );
        assert!(
            inspect_client_contract(&symbols, &image, 0x400001, 128, &rw, 4352, code_page_bytes)
                .is_err()
        );
        assert!(
            inspect_client_contract(&symbols, &image, 0x400000, 96, &rw, 4352, code_page_bytes)
                .is_err()
        );
    }

    #[test]
    fn manifest_descriptor_requires_complete_zeroed_private_storage() {
        let (image, symbols, rw) = fixture();
        for size in [0, 4096, 4351] {
            assert!(
                inspect_client_contract(
                    &symbols,
                    &image,
                    0x400000,
                    128,
                    &rw[..size],
                    4352,
                    code_page_bytes
                )
                .is_err()
            );
        }
        for memory in [4351, 8193] {
            assert!(
                inspect_client_contract(
                    &symbols,
                    &image,
                    0x400000,
                    128,
                    &rw,
                    memory,
                    code_page_bytes
                )
                .is_err()
            );
        }
        for offset in [0, 4096, 4351] {
            let mut changed = rw.clone();
            changed[offset] = 1;
            assert!(
                inspect_client_contract(
                    &symbols,
                    &image,
                    0x400000,
                    128,
                    &changed,
                    4352,
                    code_page_bytes
                )
                .is_err()
            );
        }
    }

    #[test]
    fn manifest_wrapper_symbols_reject_aliases_duplicates_and_wrong_kinds() {
        let listing = "x86_64_native_manifest_payload_start R 0\nx86_64_native_manifest_payload_end R 80\nx86_64_native_manifest_user_fault_instruction A 400050\n";
        assert!(inspect_wrapper_symbols(listing, 128, 0x400050, 0, manifest_profile).is_ok());
        for changed in [
            listing.replace("payload_start R", "payload_start D"),
            listing.replace("payload_end R 80", "payload_end R 81"),
            listing.replace("fault_instruction A 400050", "fault_instruction A 400051"),
            String::from(listing) + "x86_64_native_manifest_payload_start R 0\n",
            String::from(listing) + "x86_64_native_manifest_unreviewed R 40\n",
        ] {
            assert!(inspect_wrapper_symbols(&changed, 128, 0x400050, 0, manifest_profile).is_err());
        }
        assert!(
            inspect_wrapper_symbols(listing, 128, 0x400050, u64::MAX, manifest_profile).is_err()
        );
    }
}
