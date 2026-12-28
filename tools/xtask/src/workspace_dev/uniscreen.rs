//! Compile the freestanding Ny desktop against the same checked SDK as
//! the rite vessel. Only the workspace service supplies the private host calls.
use super::*;

const imports: &[&str] = &[
    "exec_anomalous_vessel_workspace_advance",
    "exec_anomalous_vessel_workspace_blur",
    "exec_anomalous_vessel_workspace_byte",
    "exec_anomalous_vessel_workspace_display_word",
    "exec_anomalous_vessel_workspace_glyph",
    "exec_anomalous_vessel_workspace_input",
    "exec_anomalous_vessel_workspace_layer",
    "exec_anomalous_vessel_workspace_line",
    "exec_anomalous_vessel_workspace_present",
    "exec_anomalous_vessel_workspace_radial",
    "exec_anomalous_vessel_workspace_rect",
    "exec_anomalous_vessel_workspace_round",
    "exec_anomalous_vessel_workspace_vignette",
    "nyrt_abi_version",
    "nyrt_context_begin",
    "nyrt_context_end",
    "nyrt_fail",
    "nyrt_profile_site",
];

pub(super) fn compile(root: &Path, output: &Path) -> Result<[(&'static str, OsString); 2], String> {
    let sdk = ny_vessel_artifact::checked_sdk(root)?;
    fs::create_dir_all(output).map_err(|e| format!("create {}: {e}", output.display()))?;
    let nil = output.join("guest.nil");
    let object = output.join("guest.o");
    let direct = output.join("guest.direct.o");
    let ir = output.join("guest.ll");
    for path in [&nil, &direct, &ir, &object] {
        remove_optional_file(path)?;
    }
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
    ny_vessel_artifact::run_stage(
        root,
        &sdk.join("nilcompiler"),
        &[
            "--no-bundle".into(),
            "--no-stdlib".into(),
            "--output".into(),
            nil.as_os_str().into(),
            source.join("guest/main.ny").into_os_string(),
            source.join("guest/card.ny").into_os_string(),
            source.join("guest/model.ny").into_os_string(),
            source.join("guest/drawer.ny").into_os_string(),
            source.join("guest/tooltip.ny").into_os_string(),
            source.join("guest/paint.ny").into_os_string(),
            source.join("guest/draw.ny").into_os_string(),
            vesper.into_os_string(),
            edid.into_os_string(),
            atoma.into_os_string(),
            source.join("lambda/desk_actions.ny").into_os_string(),
            source.join("lattice/stage-edges.mat").into_os_string(),
        ],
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
    ny_vessel_artifact::check_object_imports(root, &direct, imports)?;
    ny_vessel_artifact::run_stage(
        root,
        Path::new("clang-18"),
        &[
            "--no-default-config".into(),
            "--target=x86_64-pc-linux-gnu".into(),
            "-x".into(),
            "ir".into(),
            "-Oz".into(),
            "-c".into(),
            "-ffreestanding".into(),
            "-fno-pic".into(),
            "-fno-stack-protector".into(),
            "-mno-red-zone".into(),
            "-mcmodel=large".into(),
            "-mgeneral-regs-only".into(),
            "-o".into(),
            object.as_os_str().into(),
            ir.into_os_string(),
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
    ny_vessel_artifact::check_object_imports(root, &object, imports)?;
    Ok([
        ("ANOMALOUS_UNISCREEN_OBJECT", object.into_os_string()),
        (
            "ANOMALOUS_UNISCREEN_RUNTIME",
            sdk.join(ny_vessel_artifact::pinned_runtime.0)
                .into_os_string(),
        ),
    ])
}

pub(super) fn check_linked(
    root: &Path,
    path: &Path,
    listing: &str,
    elf: &parsed_elf64,
) -> Result<(), String> {
    // Require the actual Ny entry and bridge to survive the final service
    // link. All must resolve to code, never to writable state or data.
    let text = elf
        .section_headers
        .iter()
        .find(|s| s.name == ".text" && s.flags & 7 == 6)
        .ok_or("Uniscreen service has no executable text")?;
    check_symbols(listing, text.address..text.address + text.size)?;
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

fn check_symbols(listing: &str, text: std::ops::Range<u64>) -> Result<(), String> {
    for name in imports
        .iter()
        .copied()
        .chain(["__ny_entry", "__ny_host_fail", "nyrt_heap_init"])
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
    fn guest_rejects_simd_stack_copies() {
        assert!(check_registers("723e: mov %r9,0x30(%rsp)").is_ok());
        assert!(check_registers("7252: movaps 0xa0(%rsp),%xmm0").is_err());
        assert!(check_registers("7252: vmovdqu %ymm3,(%rdi)").is_err());
    }

    #[test]
    fn guest_requires_entry_bridge_and_strong_failure_hook_in_text() {
        let mut names = imports.to_vec();
        names.extend(["__ny_entry", "__ny_host_fail", "nyrt_heap_init"]);
        let mut symbols = String::new();
        for name in names {
            symbols.push_str(&format!("{name} T 1000 1\n"));
        }
        let check = |table: &str| check_symbols(table, 0x1000..0x2000);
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
}
