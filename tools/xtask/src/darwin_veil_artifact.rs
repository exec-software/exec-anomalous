//! Package only the native Ny task. The Mach-O program is a separate input to
//! the kernel link. Both use the existing xtask ELF and toolchain checks.
use super::*;
use ny_vessel_artifact::{check_object_imports, checked_sdk, pinned_runtime, run_stage};

const code_base: u64 = 0x400000;
const data_base: u64 = 0x800000;
const page: u64 = 4096;
const imports: &[&str] = &[
    "anomalous_darwin_complete",
    "anomalous_darwin_exit",
    "anomalous_darwin_request",
    "anomalous_darwin_retire",
    "nyrt_abi_version",
    "nyrt_alloc",
    "nyrt_context_begin",
    "nyrt_context_end",
    "nyrt_fail",
    "nyrt_profile_site",
];

pub(super) fn package_image(root: &Path, build: &Path) -> Result<PathBuf, String> {
    let source = root.join("vessels/anomalous-darwin-veil");
    let output = build.join("darwin-veil");
    fs::create_dir_all(&output).map_err(|e| format!("create Darwin veil directory: {e}"))?;
    for name in [
        "veil.nil",
        "veil.o",
        "entry.o",
        "veil.elf",
        "veil.bin",
        "payload.S",
        "payload.o",
    ] {
        remove_optional_file(&output.join(name))?;
    }
    let sdk = checked_sdk(root)?;
    // All intermediate paths are local to this opt-in profile. In particular
    // the linker never sees an object from the normal Ny vessel build.
    let stage = |label, program: &Path, arguments: &[OsString]| {
        run_stage(&output, program, arguments, &output, label, 0, 120)
    };
    stage(
        "compiler",
        &sdk.join("nilcompiler"),
        &[
            "--unmanaged".into(),
            "--no-stdlib".into(),
            "--no-bundle".into(),
            "--output".into(),
            "veil.nil".into(),
            source.join("darwin_veil.ny").into_os_string(),
        ],
    )?;
    stage(
        "assembler",
        &sdk.join("nilassembler"),
        &[
            "--unmanaged".into(),
            "--freestanding".into(),
            "--no-red-zone".into(),
            "--code-model".into(),
            "large".into(),
            "--output".into(),
            "veil.o".into(),
            "veil.nil".into(),
        ],
    )?;
    check_object_imports(root, &output.join("veil.o"), imports)?;
    stage(
        "entry",
        Path::new("as"),
        &[
            "--64".into(),
            "--fatal-warnings".into(),
            "-o".into(),
            "entry.o".into(),
            source.join("entry.S").into_os_string(),
        ],
    )?;
    stage(
        "linker",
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
            "veil.elf".into(),
            "entry.o".into(),
            "veil.o".into(),
            sdk.join(pinned_runtime.0).into_os_string(),
        ],
    )?;

    let path = output.join("veil.elf");
    let symbols = native_application_artifact::listing(root, &path)?;
    let bytes = fs::read(path).map_err(|e| format!("read Darwin veil: {e}"))?;
    let image = checked_image(&bytes, &parse_elf64(&bytes)?)?;
    let [request, complete, exit] = gate_sites(image, &symbols)?;
    fs::write(output.join("veil.bin"), image).map_err(|e| format!("save Darwin veil: {e}"))?;
    // The kernel receives immutable data and three return addresses. No
    // symbols or relocations from the native task resolve in its address space.
    fs::write(
        output.join("payload.S"),
        format!(
            r#".section .rodata.darwin_veil,"a",@progbits
.balign 8
.global anomalous_darwin_veil_info
.type anomalous_darwin_veil_info,@object
anomalous_darwin_veil_info:
.quad {length}, {request}, {complete}, {exit}
.size anomalous_darwin_veil_info,.-anomalous_darwin_veil_info
.balign 16
.global anomalous_darwin_veil
.type anomalous_darwin_veil,@object
anomalous_darwin_veil:
.incbin "veil.bin"
.size anomalous_darwin_veil,.-anomalous_darwin_veil
.section .note.GNU-stack,"",@progbits
"#,
            length = image.len()
        ),
    )
    .map_err(|e| format!("write Darwin veil wrapper: {e}"))?;
    stage(
        "wrapper",
        Path::new("as"),
        &["--64", "--fatal-warnings", "-o", "payload.o", "payload.S"].map(OsString::from),
    )?;
    Ok(output.join("payload.o"))
}

fn checked_image<'a>(bytes: &'a [u8], elf: &parsed_elf64) -> Result<&'a [u8], String> {
    let [rx, rw] = elf.program_headers.as_slice() else {
        return Err("Darwin veil requires exactly two loads".into());
    };
    if elf.kind != 2
        || elf.machine != 62
        || elf.entry != code_base
        || rx.file_size == 0
        || rx.file_size > 2 * page
        || rx.memory_size != rx.file_size
        || rw.file_size != 0
        || rw.memory_size != 2 * page
    {
        return Err("Darwin veil static layout changed".into());
    }
    for (load, address, flags) in [(rx, code_base, 5), (rw, data_base, 6)] {
        if load.kind != 1
            || load.flags != flags
            || load.virtual_address != address
            || load.physical_address != address
            || load.alignment != page
            || !load.offset.is_multiple_of(page)
        {
            return Err("Darwin veil load address or permissions changed".into());
        }
    }
    // Zero-fill comes from the task owner, so writable file bytes, dynamic
    // linkage, TLS and unprocessed relocations are outside this contract.
    if elf
        .section_headers
        .iter()
        .any(|section| matches!(section.kind, 4 | 6 | 9 | 11 | 19) || section.flags & 0x400 != 0)
    {
        return Err("Darwin veil has dynamic, relocation or TLS sections".into());
    }
    elf_virtual_bytes(bytes, *rx, code_base, rx.file_size as usize)
}

pub(super) fn gate_sites(image: &[u8], symbols: &str) -> Result<[u64; 3], String> {
    let mut sites = [0; 3];
    for (index, name) in [
        "darwin_request_return",
        "darwin_complete_return",
        "darwin_exit_return",
    ]
    .iter()
    .enumerate()
    {
        let address = symbol_u64_from_listing(symbols, name)?;
        let offset = address
            .checked_sub(code_base)
            .filter(|&v| v >= 7 && v < image.len() as u64)
            .ok_or_else(|| format!("Darwin veil {name} outside RX code"))?
            as usize;
        // The corresponding MOV selects the operation. Checking the INT alone
        // would allow a swapped pair of return labels to pass the build.
        if symbol_kind_from_listing(symbols, name)? != 'T'
            || image[offset - 7..offset] != [0xb8, index as u8 + 1, 0, 0, 0, 0xcd, 0xf4]
        {
            return Err(format!(
                "Darwin veil {name} has the wrong gate or operation"
            ));
        }
        sites[index] = address;
    }
    Ok(sites)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_declared_code_and_zero_fill_ranges_are_delivered() {
        let bytes = [0x90; 128];
        let loads = [(code_base, 5, 128, 128), (data_base, 6, 0, 2 * page)].map(
            |(base, flags, file_size, memory_size)| elf64_program_header {
                kind: 1,
                flags,
                offset: 0,
                virtual_address: base,
                physical_address: base,
                file_size,
                memory_size,
                alignment: page,
            },
        );
        let elf = parsed_elf64 {
            kind: 2,
            machine: 62,
            entry: code_base,
            program_headers: loads.to_vec(),
            section_headers: Vec::new(),
        };
        assert_eq!(checked_image(&bytes, &elf).unwrap(), bytes);
        assert!(checked_image(&bytes[1..], &elf).is_err());
        for (slot, flags, file_size, memory_size) in [
            (0, 7, 128, 128),
            (0, 5, 127, 128),
            (1, 7, 0, 2 * page),
            (1, 6, 1, 2 * page),
            (1, 6, 0, page),
        ] {
            let mut changed = elf.clone();
            changed.program_headers[slot] = elf64_program_header {
                flags,
                file_size,
                memory_size,
                ..loads[slot]
            };
            assert!(checked_image(&bytes, &changed).is_err());
        }
        let mut changed = elf.clone();
        changed.section_headers.push(elf64_section_header {
            name: ".rela.text".into(),
            kind: 4,
            flags: 0,
            address: 0,
            offset: 0,
            size: 24,
        });
        assert!(checked_image(&bytes, &changed).is_err());
    }

    #[test]
    fn require_the_matching_native_gate_before_each_return() {
        let symbols = "darwin_request_return T 400007\ndarwin_complete_return T 40000f\ndarwin_exit_return T 400017\n";
        let mut bytes = Vec::new();
        for operation in 1..=3 {
            bytes.extend_from_slice(&[0xb8, operation, 0, 0, 0, 0xcd, 0xf4, 0xc3]);
        }
        assert_eq!(
            gate_sites(&bytes, symbols).unwrap(),
            [0x400007, 0x40000f, 0x400017]
        );
        for changed in ["400000", "40000f", "400018", "ffffffffff"] {
            assert!(gate_sites(&bytes, &symbols.replace("400007", changed)).is_err());
        }
        for offset in [1, 5, 6, 14, 22] {
            bytes[offset] ^= 1;
            assert!(gate_sites(&bytes, symbols).is_err());
            bytes[offset] ^= 1;
        }
    }
}
