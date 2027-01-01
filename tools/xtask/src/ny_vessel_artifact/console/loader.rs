//! The loader receives the programs after boot. Only the approved identities,
//! exact file lengths and checked gate metadata travel with the kernel.
use super::*;

const max_programs: usize = 8;
const record_bytes: usize = 32 + 8 + header_bytes;
const _: () = assert!(record_bytes == 152);

pub(crate) struct catalog {
    pub(super) object: PathBuf,
    records: Vec<u8>,
    cpu: cpu_profile,
    // Retain RX only in host memory for the final negative disk check.
    images: Vec<Vec<u8>>,
}

pub(crate) fn package_catalog(
    root: &Path,
    arguments: impl Iterator<Item = OsString>,
) -> Result<catalog, String> {
    let arguments: Vec<_> = arguments.take(2 * max_programs + 1).collect();
    if arguments.is_empty() || !arguments.len().is_multiple_of(2) {
        return Err("console-loader-image requires 1 to 8 ELF SHA256 pairs".into());
    }
    let mut profile = None;
    let mut records = Vec::new();
    let mut images = Vec::new();
    for pair in arguments.chunks_exact(2) {
        let path = Path::new(&pair[0]);
        let digest = pair[1].to_str().ok_or("invalid console loader digest")?;
        // Inspect this one bounded snapshot to select the per-layout file limit.
        let (bytes, hash) = approved_input(path, digest, expanded_elf_bytes)?;
        if records
            .chunks_exact(record_bytes)
            .any(|row| row[..32] == hash)
        {
            return Err("duplicate console loader SHA-256".into());
        }
        // Reuse the fixed-offset ELF inspector but never write a payload wrapper.
        let (payload, cpu) = inspect(&bytes, delivery::post_boot)?;
        // The kernel profile is fixed at build time and the catalog pins
        // every byte, including the binding version. Never silently extend
        // floating-point access to a general-register program.
        if *profile.get_or_insert(cpu) != cpu {
            return Err("console loader requires one CPU profile per catalog".into());
        }
        records.extend_from_slice(&hash);
        records.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        records.extend(
            header_words(&payload)
                .into_iter()
                .flat_map(u64::to_le_bytes),
        );
        images.push(payload.image);
    }
    let output = root.join("build/console-loader");
    fs::create_dir_all(&output).map_err(|e| format!("create console loader directory: {e}"))?;
    fs::write(output.join("catalog.bin"), &records)
        .map_err(|e| format!("write console loader catalog: {e}"))?;
    fs::write(
        output.join("catalog.S"),
        r#"
.section .rodata.console_catalog,"a",@progbits
.balign 8
.global x86_64_console_catalog_start
.global x86_64_console_catalog_end
x86_64_console_catalog_start:
.incbin "catalog.bin"
x86_64_console_catalog_end:
.section .note.GNU-stack,"",@progbits
"#,
    )
    .map_err(|e| format!("write console loader wrapper: {e}"))?;
    run_stage(
        &output,
        Path::new("as"),
        &[
            "--64".into(),
            "--fatal-warnings".into(),
            "-o".into(),
            "catalog.o".into(),
            "catalog.S".into(),
        ],
        &output,
        "catalog",
        0,
        120,
    )?;
    Ok(catalog {
        cpu: profile.ok_or("empty console catalog")?,
        object: output.join("catalog.o"),
        records,
        images,
    })
}

impl catalog {
    pub(crate) fn profile(&self) -> &'static [&'static str] {
        match self.cpu {
            cpu_profile::general_registers => &loader_features,
            cpu_profile::x87_sse2 => &fp_loader_features,
        }
    }

    pub(super) fn verify(&self, disk: &[u8], kernel: &[u8], symbols: &str) -> Result<(), String> {
        let linked = linked_range(kernel, symbols, "x86_64_console_catalog")?;
        if linked != self.records {
            return Err("linked console catalog differs from the approved records".into());
        }
        if symbols.contains("x86_64_ny_vessel_header_")
            || symbols.contains("x86_64_ny_vessel_payload_")
        {
            return Err("console loader unexpectedly links an embedded vessel".into());
        }
        for image in &self.images {
            if disk.windows(image.len()).any(|window| window == image) {
                return Err("console loader disk contains approved application code".into());
            }
        }
        Ok(())
    }
}
