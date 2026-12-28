//! Package one explicitly approved Dimension executable for the console proof.
//! The digest binds this invocation to bytes the caller reviewed. It does not
//! authenticate a compiler or confer any guest rights.
use super::*;

const feature: &str = "ny_console_vessel_test";
pub(crate) const features: [&str; 2] = [ny_vessel_smoke::feature, feature];
const input_budget: usize = 1024 * 1024;

pub(crate) fn check_profile(selected: &[&str], supplied: bool) -> Result<(), String> {
    if (supplied && selected != features) || (!supplied && selected.contains(&feature)) {
        return Err("console vessel requires exactly its own features and a checked ELF".into());
    }
    Ok(())
}

pub(crate) fn package_image(root: &Path, path: &Path, digest: &str) -> Result<artifact, String> {
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(
            "expected 64 lowercase hexadecimal digits for the console vessel SHA-256".into(),
        );
    }
    // Do not hand the source path to nm, a second reader, or the linker.
    let bytes = proof_input::read(path, input_budget)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    if program_manifest::hex(&anomalous_program_manifest::sha256(&bytes)) != digest {
        return Err("console vessel SHA-256 mismatch".into());
    }
    let output = root.join("build/console-vessel");
    let payload = inspect(&bytes, output.join("payload.o"))?;
    fs::create_dir_all(&output).map_err(|e| format!("create console vessel directory: {e}"))?;
    write_wrapper(root, &output, &payload)?;
    println!(
        "Console vessel inspected: sha256={digest} rx_bytes={} entry={:#x}",
        payload.image.len(),
        payload.entry
    );
    Ok(payload)
}

/// Read the linked ranges back from the disk that Threshold will boot.
/// A successful inspection of a wrapper alone cannot detect a stale link.
pub(crate) fn verify_disk(
    root: &Path,
    kernel_elf: &Path,
    path: &Path,
    manifest: &threshold_manifest,
    payload: &artifact,
) -> Result<(), String> {
    let disk = proof_input::read(path, disk_size as usize)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    let sector = (manifest_lba * sector_size) as usize;
    if disk.len() != disk_size as usize
        || disk[sector..sector + manifest_sector_size] != manifest.encode()
    {
        return Err("console disk size or Threshold manifest changed".into());
    }
    let kernel = checked_extents(&disk, manifest)?;
    let symbols = listing(root, kernel_elf)?;
    verify_linked(kernel, &symbols, payload)?;
    let digest = program_manifest::hex(&anomalous_program_manifest::sha256(&disk));
    println!("Console vessel disk verified: sha256={digest}");
    Ok(())
}

fn checked_extents<'a>(disk: &'a [u8], manifest: &threshold_manifest) -> Result<&'a [u8], String> {
    let read = |lba: u64, extent: &image_extent| {
        let offset = (lba * sector_size) as usize;
        disk.get(offset..offset + extent.file_size as usize)
            .filter(|bytes| fnv_1a(bytes) == extent.hash)
            .ok_or("console disk extent differs from Threshold manifest".to_string())
    };
    read(stage_2_lba, &manifest.stage_2)?;
    read(
        stage_2_lba + u64::from(manifest.stage_2.sector_count),
        &manifest.kernel,
    )
}

fn verify_linked(kernel: &[u8], symbols: &str, payload: &artifact) -> Result<(), String> {
    let offset = |name: &str| {
        symbol_u64_from_listing(symbols, name)?
            .checked_sub(u64::from(kernel_load_address))
            .filter(|value| *value <= kernel.len() as u64)
            .map(|value| value as usize)
            .ok_or_else(|| format!("console symbol outside kernel: {name}"))
    };
    let rodata = offset("kernel_rodata_start")?..offset("kernel_rodata_end")?;
    let bytes = |name: &str| {
        let start = offset(&format!("x86_64_ny_vessel_{name}_start"))?;
        let end = offset(&format!("x86_64_ny_vessel_{name}_end"))?;
        if start < rodata.start || end > rodata.end || start >= end {
            return Err(format!("invalid linked console {name} extent"));
        }
        Ok(&kernel[start..end])
    };
    let header: Vec<u8> = header_words(payload)
        .into_iter()
        .flat_map(u64::to_le_bytes)
        .collect();
    if bytes("header")? != header || bytes("payload")? != payload.image {
        return Err("linked console vessel differs from the approved ELF".into());
    }
    Ok(())
}

fn inspect(bytes: &[u8], wrapper: PathBuf) -> Result<artifact, String> {
    // Bound both tables before allocating or reading names. Dimension links
    // through the vessel script with two LOADs and retains its static symbols.
    if elf_u16(bytes, 56)? != 2 || elf_u16(bytes, 60)? != 8 || elf_u16(bytes, 62)? != 7 {
        return Err(
            "expected the two LOADs and eight sections of a Dimension console vessel".into(),
        );
    }
    let elf = parse_elf64(bytes)?;
    if elf.kind != 2 || elf.machine != 62 || elf.entry != image_base || elf_u64(bytes, 32)? != 64 {
        return Err("expected a fixed-entry x86-64 console vessel executable".into());
    }
    let rx = elf.program_headers[0];
    let rw = elf.program_headers[1];
    if rx.kind != 1
        || rx.flags != 5
        || rx.offset != page_size
        || rx.virtual_address != image_base
        || rx.physical_address != image_base
        || rx.alignment != page_size
        || !(1..=image_pages * page_size).contains(&rx.file_size)
        || rx.file_size != rx.memory_size
    {
        return Err("invalid console vessel RX load".into());
    }
    if rw.kind != 1
        || rw.flags != 6
        || rw.offset != 0
        || rw.virtual_address != state_base
        || rw.physical_address != state_base
        || rw.alignment != page_size
        || rw.file_size != 0
        || rw.memory_size != mailbox_base - state_base
    {
        return Err("expected zero-filled console vessel state and arena pages".into());
    }

    // Only these output sections survive the linker script. In particular
    // there can be no interpreter, dynamic symbol table or relocations.
    let sections = &elf.section_headers;
    let expected = [
        ("", 0, 0),
        (".text", 1, 6),
        (".rodata", 1, 2),
        (".bss", 8, 3),
        (".arena", 8, 3),
        (".symtab", 2, 0),
        (".strtab", 3, 0),
        (".shstrtab", 3, 0),
    ];
    for (section, (name, kind, flags)) in sections.iter().zip(expected) {
        // The large code model may mark input code, data, or BSS as LARGE.
        let optional = if matches!(name, ".text" | ".rodata" | ".bss") {
            0x1000_0000
        } else {
            0
        };
        if section.name != name || section.kind != kind || section.flags & !optional != flags {
            return Err(format!(
                "unexpected console vessel section or permissions for {name}"
            ));
        }
    }
    let text = &sections[1];
    let rodata = &sections[2];
    let state = &sections[3];
    let arena = &sections[4];
    if text.address != image_base
        || text.offset != rx.offset
        || text.size == 0
        || text.size > rx.file_size
        || rodata.offset < text.offset + text.size
        || rodata.offset + rodata.size != rx.offset + rx.file_size
        || rodata.address != image_base + (rodata.offset - rx.offset)
        || state.address != state_base
        || !(8..=page_size).contains(&state.size)
        || arena.address != arena_base
        || arena.size != page_size
    {
        return Err("console vessel sections disagree with the load map".into());
    }

    let symbols = defined_symbols(bytes, sections)?;
    let lookup = |name: &str| {
        let &(section, address) = symbols
            .get(name)
            .ok_or_else(|| format!("console vessel is missing {name}"))?;
        let valid = match name {
            "anomalous_ny_vessel_arena_start" | "anomalous_ny_vessel_arena_end" => section == 4,
            "anomalous_ny_vessel_state_start" => section == 3,
            "anomalous_ny_vessel_mode" => section == 3 && address <= state_base + state.size - 8,
            _ => section == 1 && (image_base..image_base + text.size).contains(&address),
        };
        if !valid {
            return Err(format!("invalid console vessel symbol {name}"));
        }
        Ok(address)
    };
    lookup("__ny_entry")?;
    lookup("anomalous_main")?;
    let image = elf_virtual_bytes(bytes, rx, image_base, rx.file_size as usize)?.to_vec();
    let payload = checked_artifact(wrapper, image, "anomalous_ny_vessel_peer_entry", lookup)?;
    // The dispatcher chooses between these two continuations. Each must
    // follow the binding's INT 0xf3 and identify a different instruction.
    let follows_gate = |address: u64| {
        let resume = (address - image_base) as usize;
        payload.image[..resume].ends_with(&[0xcd, 0xf3])
    };
    if payload.console_return == payload.exit_return
        || !follows_gate(payload.console_return)
        || !follows_gate(payload.exit_return)
    {
        return Err("invalid console vessel gate continuations".into());
    }
    Ok(payload)
}

// Parse only the retained static symbol table in the checked snapshot. The
// shared ELF parser has already checked every file-backed section extent.
fn defined_symbols<'a>(
    bytes: &'a [u8],
    sections: &[elf64_section_header],
) -> Result<BTreeMap<&'a str, (u16, u64)>, String> {
    let table_header = table_entry_offset(elf_u64(bytes, 40)?, 5, 64, bytes.len())?;
    let table = &sections[5];
    let names = &sections[6];
    if elf_u32(bytes, table_header + 40)? != 6
        || elf_u64(bytes, table_header + 56)? != 24
        || table.size < 24
        || !table.size.is_multiple_of(24)
    {
        return Err("invalid console vessel symbol table".into());
    }
    let entries = &bytes[table.offset as usize..(table.offset + table.size) as usize];
    let strings = &bytes[names.offset as usize..(names.offset + names.size) as usize];
    if entries[..24] != [0; 24] || strings.first() != Some(&0) {
        return Err("invalid console vessel null symbol or string table".into());
    }
    let mut symbols = BTreeMap::new();
    for entry in entries.chunks_exact(24).skip(1) {
        let section = elf_u16(entry, 6)?;
        // A resolved symbol is absolute (SHN_ABS) or belongs to one of
        // the four mapped sections. This also excludes weak imports.
        if !matches!(section, 1..=4 | 0xfff1) {
            return Err("console vessel has an undefined, common or invalid symbol".into());
        }
        if entry[4] >> 4 != 1 {
            continue;
        }
        let suffix = strings
            .get(elf_u32(entry, 0)? as usize..)
            .ok_or("invalid console vessel symbol name")?;
        // Only global ABI labels can supply the wrapper. Avoid scanning a
        // potentially long unrelated C++ symbol for every record.
        if !suffix.starts_with(b"anomalous_ny_vessel_")
            && !suffix.starts_with(b"anomalous_main\0")
            && !suffix.starts_with(b"__ny_entry\0")
        {
            continue;
        }
        let end = suffix
            .iter()
            .take(128)
            .position(|&byte| byte == 0)
            .ok_or("invalid console vessel ABI name")?;
        let name =
            std::str::from_utf8(&suffix[..end]).map_err(|_| "invalid console vessel ABI name")?;
        if symbols
            .insert(name, (section, elf_u64(entry, 8)?))
            .is_some()
        {
            return Err(format!("duplicate console vessel symbol {name}"));
        }
    }
    Ok(symbols)
}

#[cfg(test)]
mod tests;
