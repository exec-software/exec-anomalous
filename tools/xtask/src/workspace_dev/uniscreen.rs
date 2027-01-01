//! Compile the freestanding Ny desktop against the same checked SDK as
//! the rite vessel. Only the workspace service supplies the private host calls.
use super::*;

const imports: &[&str] = &[
    "exec_anomalous_vessel_workspace_advance",
    "exec_anomalous_vessel_workspace_blur",
    "exec_anomalous_vessel_workspace_byte",
    "exec_anomalous_vessel_workspace_canvas_profile",
    "exec_anomalous_vessel_workspace_desks_profile",
    "exec_anomalous_vessel_workspace_display_word",
    "exec_anomalous_vessel_workspace_ember_tide",
    "exec_anomalous_vessel_workspace_ember_tide_palette",
    "exec_anomalous_vessel_workspace_glyph",
    "exec_anomalous_vessel_workspace_input",
    "exec_anomalous_vessel_workspace_layer",
    "exec_anomalous_vessel_workspace_line",
    "exec_anomalous_vessel_workspace_present",
    "exec_anomalous_vessel_workspace_radial",
    "exec_anomalous_vessel_workspace_rect",
    "exec_anomalous_vessel_workspace_round",
    "exec_anomalous_vessel_workspace_views_profile",
    "exec_anomalous_vessel_workspace_vignette",
    "nyrt_abi_version",
    "nyrt_context_begin",
    "nyrt_context_end",
    "nyrt_fail",
    "nyrt_profile_site",
];

const sdma_entry: &str = "exec_anomalous_vesper_radeon_sdma_guest";
const sdma_emit: &str = "exec_anomalous_vesper_radeon_sdma_guest_emit";
const sdma_mode: &str = "exec_anomalous_vesper_radeon_sdma_guest_mode";
const sdma_imports: &[&str] = &[
    sdma_emit,
    sdma_mode,
    "nyrt_abi_version",
    "nyrt_context_begin",
    "nyrt_context_end",
    "nyrt_fail",
    "nyrt_profile_site",
];

pub(super) fn compile(
    root: &Path,
    output: &Path,
    queued: bool,
) -> Result<Vec<(&'static str, OsString)>, String> {
    let sdk = ny_vessel_artifact::checked_sdk(root)?;
    let source = root.join("oculus/src/oculus");
    let vesper = root.join("vesper/radeon/code/vesper/radeon.ny");
    if !vesper.is_file() {
        return Err("initialize the driver with git submodule update --init vesper/radeon".into());
    }
    let edid = root.join("vesper/edid/code/vesper/edid.ny");
    if !edid.is_file() {
        return Err("initialize the driver with git submodule update --init vesper/edid".into());
    }
    let atoma = root.join("vessels/atoma/code/vessels/atoma.ny");
    if !atoma.is_file() {
        return Err("initialize Atoma with git submodule update --init vessels/atoma".into());
    }
    let object = compile_object(
        root,
        &sdk,
        output,
        &[
            source.join("guest/main.ny"),
            source.join("guest/card.ny"),
            source.join("guest/model.ny"),
            source.join("guest/drawer.ny"),
            source.join("guest/tooltip.ny"),
            source.join("guest/paint.ny"),
            source.join("guest/draw.ny"),
            vesper.clone(),
            edid,
            atoma,
            source.join("lambda/desk_actions.ny"),
            source.join("lattice/stage-edges.mat"),
        ],
        imports,
    )?;
    let mut inputs = vec![("ANOMALOUS_UNISCREEN_OBJECT", object.into_os_string())];
    if queued {
        // Keep the packet builder out of the desktop object. Both Ny units
        // expose __ny_entry, so give only the second entry its own link name.
        let directory = output.join("sdma");
        let driver = vesper.with_extension("");
        let packet = compile_object(
            root,
            &sdk,
            &directory,
            &[driver.join("sdma_guest.ny"), driver.join("sdma.ny"), vesper],
            sdma_imports,
        )?;
        let renamed = directory.join("packet.o");
        remove_optional_file(&renamed)?;
        ny_vessel_artifact::run_stage(
            root,
            Path::new("objcopy"),
            &[
                "--redefine-sym".into(),
                format!("__ny_entry={sdma_entry}").into(),
                packet.into_os_string(),
                renamed.as_os_str().into(),
            ],
            &directory,
            "rename",
            0,
            120,
        )?;
        ny_vessel_artifact::check_object_imports(root, &renamed, &scalar_imports(sdma_imports))?;
        inputs.push(("ANOMALOUS_UNISCREEN_SDMA_OBJECT", renamed.into_os_string()));
    }
    inputs.push((
        "ANOMALOUS_UNISCREEN_RUNTIME",
        sdk.join(ny_vessel_artifact::pinned_runtime.0)
            .into_os_string(),
    ));
    Ok(inputs)
}

fn compile_object(
    root: &Path,
    sdk: &Path,
    output: &Path,
    sources: &[PathBuf],
    expected: &[&str],
) -> Result<PathBuf, String> {
    fs::create_dir_all(output).map_err(|e| format!("create {}: {e}", output.display()))?;
    let nil = output.join("guest.nil");
    let object = output.join("guest.o");
    let direct = output.join("guest.direct.o");
    let ir = output.join("guest.ll");
    let scalar = output.join("guest.scalar.ll");
    for path in [&nil, &direct, &ir, &scalar, &object] {
        remove_optional_file(path)?;
    }
    let mut arguments = vec![
        "--no-bundle".into(),
        "--no-stdlib".into(),
        "--output".into(),
        nil.as_os_str().to_owned(),
    ];
    arguments.extend(sources.iter().map(|path| path.as_os_str().to_owned()));
    ny_vessel_artifact::run_stage(
        root,
        &sdk.join("nilcompiler"),
        &arguments,
        output,
        "compiler",
        0,
        120,
    )?;
    ny_vessel_artifact::run_stage(
        root,
        &sdk.join("nilassembler"),
        &[
            "--unmanaged".into(),
            "--freestanding".into(),
            "--no-red-zone".into(),
            "--code-model".into(),
            "large".into(),
            "--output".into(),
            direct.as_os_str().into(),
            "--emit-llvm".into(),
            ir.as_os_str().into(),
            nil.into_os_string(),
        ],
        output,
        "assembler",
        0,
        120,
    )?;
    // Check the unoptimized object too. Dead code removal must not hide an
    // unexpected import from the pinned assembler. The workspace maps at
    // a high address and saves no SIMD state, even during transitions.
    ny_vessel_artifact::check_object_imports(root, &direct, expected)?;
    let source = fs::read_to_string(&ir).map_err(|e| format!("read {}: {e}", ir.display()))?;
    let specialized = freestanding_profile(&source, ny_vessel_artifact::pinned_runtime.1)?;
    fs::write(&scalar, specialized).map_err(|e| format!("write {}: {e}", scalar.display()))?;
    ny_vessel_artifact::run_stage(
        root,
        Path::new("clang-18"),
        &[
            "--no-default-config".into(),
            "--target=x86_64-pc-linux-gnu".into(),
            "-x".into(),
            "ir".into(),
            "-Oz".into(),
            // Keep slot dispatch scalar. LLVM would otherwise materialize a
            // relocated table of writable pointers in read-only image data.
            "-mllvm".into(),
            "-switch-to-lookup=false".into(),
            "-c".into(),
            "-ffreestanding".into(),
            // The final service is fixed at a high address, but its text,
            // constants and private data all fit in one signed RIP span.
            // Resolve local references at the static link. The workspace
            // script still rejects residual GOT, PLT and oversized images.
            "-fpie".into(),
            "-fno-stack-protector".into(),
            "-mno-red-zone".into(),
            "-mcmodel=small".into(),
            "-mgeneral-regs-only".into(),
            "-o".into(),
            object.as_os_str().into(),
            scalar.into_os_string(),
        ],
        output,
        "optimize",
        0,
        120,
    )
    .map_err(|error| {
        format!(
            "{error}. Uniscreen requires clang-18. See {}",
            output.join("optimize.stderr").display()
        )
    })?;
    ny_vessel_artifact::check_object_imports(root, &object, &scalar_imports(expected))?;
    Ok(object)
}

fn scalar_imports<'a>(expected: &[&'a str]) -> Vec<&'a str> {
    expected
        .iter()
        .copied()
        .filter(|name| *name != "nyrt_profile_site")
        .collect()
}

// checked_sdk has already verified the archive. Its profiling hook is
// just endbr64 + ret. Tell LLVM that fact only for this reviewed archive
// and declaration. Preserve the direct object and original IR for audit.
fn freestanding_profile(ir: &str, digest: &str) -> Result<String, String> {
    const reviewed: &str = "e9cfa0dfab9009bf23ec76369be2dc43af43dd1cbf0cbc76aac37bbea4a34a51";
    const declaration: &str = "declare void @nyrt_profile_site(ptr, ptr, i64)";
    if digest != reviewed || ir.lines().filter(|line| *line == declaration).count() != 1 {
        return Err("review Uniscreen profiling hook before specializing this runtime".into());
    }
    let mut output = String::with_capacity(ir.len() + 48);
    for line in ir.lines() {
        output.push_str(line);
        if line == declaration {
            output.push_str(" nounwind willreturn memory(none)");
        }
        output.push('\n');
    }
    Ok(output)
}

pub(super) fn check_linked(
    root: &Path,
    path: &Path,
    listing: &str,
    elf: &parsed_elf64,
    queued: bool,
) -> Result<(), String> {
    // Require the actual Ny entry and bridge to survive the final service
    // link. All must resolve to code, never to writable state or data.
    let text = elf
        .section_headers
        .iter()
        .find(|s| s.name == ".text" && s.flags & 7 == 6)
        .ok_or("Uniscreen service has no executable text")?;
    check_symbols(listing, text.address..text.address + text.size, queued)?;
    // A wide Ny call can cause the pinned backend to copy integer stack
    // arguments through XMM. This service has no SIMD execution profile.
    // Check the final code, including functions omitted by the boot path.
    let code = run_output_checked(
        root,
        "objdump",
        [
            "--disassemble".into(),
            "--section=.text".into(),
            "--no-show-raw-insn".into(),
            path.as_os_str().to_owned(),
        ],
    )?;
    check_registers(std::str::from_utf8(&code).map_err(|_| "invalid guest disassembly")?)
}

fn check_registers(code: &str) -> Result<(), String> {
    if let Some(line) = code.lines().find(|line| {
        ["%xmm", "%ymm", "%zmm", "%mm"]
            .iter()
            .any(|register| line.contains(register))
    }) {
        return Err(format!(
            "Uniscreen requires scalar guest code at {}",
            line.trim()
        ));
    }
    Ok(())
}

fn check_symbols(listing: &str, text: std::ops::Range<u64>, queued: bool) -> Result<(), String> {
    let packet = [sdma_entry, sdma_emit, sdma_mode];
    if !queued
        && listing.lines().any(|line| {
            line.split_whitespace()
                .next()
                .is_some_and(|name| packet.contains(&name))
        })
    {
        return Err("ordinary Uniscreen service contains a queued SDMA symbol".into());
    }
    for name in imports
        .iter()
        .copied()
        .chain(["__ny_entry", "__ny_host_fail", "nyrt_heap_init"])
        .chain(packet.into_iter().filter(|_| queued))
    {
        let address = symbol_u64_from_listing(listing, name)?;
        // In particular, the runtime's weak failure hook must have been
        // replaced by the workspace bridge's controlled withdrawal.
        if symbol_kind_from_listing(listing, name)? != 'T' || !text.contains(&address) {
            return Err(format!(
                "Uniscreen needs a defined function in executable text for {name}"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_hint_is_limited_to_the_verified_freestanding_hook() {
        let digest = ny_vessel_artifact::pinned_runtime.1;
        let hook = "declare void @nyrt_profile_site(ptr, ptr, i64)";
        let caller = "call void @nyrt_profile_site(ptr @0, ptr @1, i64 7)";
        let source = format!("{caller}\n; {hook}\n{hook}\n");
        assert_eq!(
            freestanding_profile(&source, digest).unwrap(),
            format!("{caller}\n; {hook}\n{hook} nounwind willreturn memory(none)\n")
        );
        assert!(freestanding_profile(&source, "another archive").is_err());
        assert!(freestanding_profile(&source.replace("i64)", "i32)"), digest).is_err());
        assert!(freestanding_profile(&format!("{source}{hook}"), digest).is_err());
    }

    #[test]
    fn guest_rejects_simd_stack_copies() {
        assert!(check_registers("723e: mov %r9,0x30(%rsp)").is_ok());
        assert!(check_registers("7252: movaps 0xa0(%rsp),%xmm0").is_err());
        assert!(check_registers("7252: vmovdqu %ymm3,(%rdi)").is_err());
    }

    fn desktop_symbols() -> String {
        let mut names = imports.to_vec();
        names.extend(["__ny_entry", "__ny_host_fail", "nyrt_heap_init"]);
        let mut symbols = String::new();
        for name in names {
            symbols.push_str(&format!("{name} T 1000 1\n"));
        }
        symbols
    }

    #[test]
    fn guest_requires_entry_bridge_and_strong_failure_hook_in_text() {
        let symbols = desktop_symbols();
        let check = |table: &str| check_symbols(table, 0x1000..0x2000, false);
        assert!(check(&symbols).is_ok());
        assert!(check(&symbols.replace("__ny_entry ", "absent ")).is_err());
        assert!(check(&symbols.replace("__ny_host_fail T", "__ny_host_fail W")).is_err());
        assert!(
            check(&symbols.replace(
                "exec_anomalous_vessel_workspace_present T 1000",
                "exec_anomalous_vessel_workspace_present T 2000"
            ))
            .is_err()
        );
    }

    #[test]
    fn guest_requires_all_sdma_symbols_in_text_only_for_the_queue() {
        let desktop = desktop_symbols();
        let check = |table: &str| check_symbols(table, 0x1000..0x2000, true);
        assert!(check(&desktop).is_err());
        let symbols =
            format!("{desktop}{sdma_entry} T 1100 2\n{sdma_emit} T 1200 2\n{sdma_mode} T 1300 2\n");
        assert!(check(&symbols).is_ok());
        assert!(check_symbols(&symbols, 0x1000..0x2000, false).is_err());
        for name in [sdma_entry, sdma_emit, sdma_mode] {
            assert!(check(&symbols.replace(&format!("{name} T"), "absent T")).is_err());
            assert!(check(&symbols.replace(&format!("{name} T"), &format!("{name} W"))).is_err());
            assert!(
                check(&symbols.replace(&format!("{name} T 1"), &format!("{name} T 2"))).is_err()
            );
            let only = format!("{desktop}{name} T 1100 2\n");
            assert!(check_symbols(&only, 0x1000..0x2000, false).is_err());
        }
    }
}
