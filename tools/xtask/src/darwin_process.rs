//! Explicit x86-64 Darwin profile. Build a self-contained Mach-O fixture and
//! review one supplied image. Never chase `LC_LOAD_DYLINKER`, install names or
//! host search paths, and never run any of the inspected bytes.
//!
//! The fixture is written here rather than taken from a Mac, so the first
//! Darwin checkpoint needs no Apple bytes at all. See ADR 0240 and ADR 0241.
use anomalous_macho_adapter::{
    cpu_type_x86_64, darwin_trap, entry_point, identity, lc_segment_64, lc_unixthread, mh_execute,
    mh_noundefs, segment, universal, vm_prot_execute, vm_prot_read, x86_thread_state64,
    x86_thread_state64_count, {self as macho},
};
use std::{
    ffi::OsString,
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

/// A reviewed Darwin image is small. `dyld` itself is under a megabyte; this
/// bound exists so a wrong path fails immediately rather than after a long
/// read.
pub(super) const inspection_bytes: u64 = 16 * 1024 * 1024;

const page_bytes: u64 = 4096;
/// Darwin reserves the whole low four gibibytes, so a null dereference faults
/// no matter how large the offset applied to it.
const pagezero_bytes: u64 = 0x1_0000_0000;
const text_base: u64 = pagezero_bytes;
/// Deterministic. The fixture writes this and exits zero.
const fixture_message: &[u8] = b"anomalous\n";

/// Render protection the way `llvm-readobj` does, so a reviewer can compare
/// our report with an independent tool line by line.
fn protection(value: u32) -> String {
    let mut text = String::new();
    text.push(if value & vm_prot_read != 0 { 'r' } else { '-' });
    text.push(if value & macho::vm_prot_write != 0 {
        'w'
    } else {
        '-'
    });
    text.push(if value & vm_prot_execute != 0 {
        'x'
    } else {
        '-'
    });
    text
}

pub(super) fn sha256(bytes: &[u8]) -> Result<String, String> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("run sha256sum: {error}"))?;
    child
        .stdin
        .take()
        .ok_or("sha256sum stdin")?
        .write_all(bytes)
        .map_err(|error| format!("write to sha256sum: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("wait for sha256sum: {error}"))?;
    if !output.status.success() {
        return Err("sha256sum failed".into());
    }
    let text = String::from_utf8(output.stdout).map_err(|_| "sha256sum output")?;
    Ok(text
        .split_whitespace()
        .next()
        .ok_or("sha256sum output")?
        .to_string())
}

fn segment_command(name: &[u8], entry: &segment) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(72);
    bytes.extend_from_slice(&lc_segment_64.to_le_bytes());
    bytes.extend_from_slice(&72u32.to_le_bytes());
    let mut padded = [0u8; 16];
    padded[..name.len()].copy_from_slice(name);
    bytes.extend_from_slice(&padded);
    bytes.extend_from_slice(&entry.vm_address.to_le_bytes());
    bytes.extend_from_slice(&entry.vm_size.to_le_bytes());
    bytes.extend_from_slice(&entry.file_offset.to_le_bytes());
    bytes.extend_from_slice(&entry.file_size.to_le_bytes());
    bytes.extend_from_slice(&entry.max_protection.to_le_bytes());
    bytes.extend_from_slice(&entry.initial_protection.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes
}

/// The caller checks each BSD reply before making its next call. Set CF to
/// the opposite of the expected result immediately before each SYSCALL, then
/// branch on it before any instruction can overwrite the returned flags.
fn fixture_code() -> Vec<u8> {
    let write = darwin_trap::unix_selector(darwin_trap::unix_number::write) as u32;
    let exit = darwin_trap::unix_selector(darwin_trap::unix_number::exit) as u32;
    let count = fixture_message.len() as u32;
    let mut code = Vec::new();
    let mut failures = Vec::new();
    let mut lea = 0;
    for (fd, set_flags, bad_carry, expected) in [
        (u32::MAX, 0xf8, 0x73, 9), // write(-1, ...) with CLC, JNC on missing EBADF carry
        (1, 0xf9, 0x72, count as u8), // write(1, ...) with STC, JC on error
    ] {
        code.push(0xb8); // mov $write, %eax
        code.extend_from_slice(&write.to_le_bytes());
        code.push(0xbf); // mov $fd, %edi
        code.extend_from_slice(&fd.to_le_bytes());
        if fd == u32::MAX {
            // Retry directly with the RSI and RDX preserved across EBADF.
            lea = code.len();
            code.extend_from_slice(&[0x48, 0x8d, 0x35, 0, 0, 0, 0]); // lea message(%rip), %rsi
            code.push(0xba); // mov $count, %edx
            code.extend_from_slice(&count.to_le_bytes());
        }
        code.extend_from_slice(&[set_flags, 0x0f, 0x05]); // clc/stc, syscall

        code.push(bad_carry);
        failures.push(code.len());
        code.push(0);
        code.extend_from_slice(&[0x48, 0x83, 0xf8, expected, 0x75]); // cmp $expected, %rax; jne
        failures.push(code.len());
        code.push(0);
        if fd == u32::MAX {
            code.extend_from_slice(&[0x48, 0x83, 0xfa, count as u8]); // cmp $count, %rdx
        } else {
            code.extend_from_slice(&[0x48, 0x85, 0xd2]); // test %rdx, %rdx
        }
        code.push(0x75); // jne
        failures.push(code.len());
        code.push(0);
    }
    // mov $exit, %eax; xor %edi, %edi; syscall
    code.push(0xb8);
    code.extend_from_slice(&exit.to_le_bytes());
    code.extend_from_slice(&[0x31, 0xff, 0x0f, 0x05]);

    // A mismatched reply or a returning exit must never reach the message.
    let fail = code.len();
    code.extend_from_slice(&[0x0f, 0x0b]); // ud2
    for offset in failures {
        code[offset] = i8::try_from(fail - (offset + 1)).expect("short branch to ud2") as u8;
    }
    let displacement = (code.len() - (lea + 7)) as i32;
    code[lea + 3..lea + 7].copy_from_slice(&displacement.to_le_bytes());
    code.extend_from_slice(fixture_message);
    code
}

pub(super) fn fixture() -> Vec<u8> {
    image_with_code(&fixture_code())
}

const command_bytes: u32 = 72 + 72 + 184;
const header_end: usize = 32 + command_bytes as usize;

pub(super) fn image_with_code(code: &[u8]) -> Vec<u8> {
    image_with_entry(code, text_base + header_end as u64)
}

/// Keep the linked caller at its own absolute address. Code includes all
/// padding from the end of the Mach-O load commands through the first byte.
pub(super) fn image_with_entry(code: &[u8], entry: u64) -> Vec<u8> {
    let mut image = image_header(header_end + code.len(), entry);
    image.extend_from_slice(code);
    image
}

/// Compose the shared static image header. `LC_UNIXTHREAD` names the entry as an address, so
/// the image is not position independent and must not claim to be: a loader
/// that slid it would send control somewhere else entirely.
pub(super) fn image_header(image_bytes: usize, entry: u64) -> Vec<u8> {
    let text_file_bytes = image_bytes as u64;

    let mut image = Vec::new();
    image.extend_from_slice(&macho::mh_magic_64.to_le_bytes());
    image.extend_from_slice(&cpu_type_x86_64.to_le_bytes());
    image.extend_from_slice(&3u32.to_le_bytes());
    image.extend_from_slice(&mh_execute.to_le_bytes());
    image.extend_from_slice(&3u32.to_le_bytes());
    image.extend_from_slice(&command_bytes.to_le_bytes());
    image.extend_from_slice(&mh_noundefs.to_le_bytes());
    image.extend_from_slice(&0u32.to_le_bytes());

    image.extend_from_slice(&segment_command(
        b"__PAGEZERO",
        &segment {
            vm_size: pagezero_bytes,
            ..segment::default()
        },
    ));
    image.extend_from_slice(&segment_command(
        b"__TEXT",
        &segment {
            vm_address: text_base,
            vm_size: page_bytes,
            file_offset: 0,
            file_size: text_file_bytes,
            max_protection: vm_prot_read | vm_prot_execute,
            initial_protection: vm_prot_read | vm_prot_execute,
            ..segment::default()
        },
    ));

    image.extend_from_slice(&lc_unixthread.to_le_bytes());
    image.extend_from_slice(&184u32.to_le_bytes());
    image.extend_from_slice(&x86_thread_state64.to_le_bytes());
    image.extend_from_slice(&x86_thread_state64_count.to_le_bytes());
    let mut state = [0u64; 21];
    state[macho::thread_state_rip] = entry;
    // A stack the guest will supply; recorded so the entry state is complete.
    state[macho::thread_state_rsp] = 0x7ffe_fff0_0000;
    for register in state {
        image.extend_from_slice(&register.to_le_bytes());
    }

    debug_assert_eq!(image.len(), header_end);
    image
}

pub(super) fn build_fixture(args: Vec<OsString>) -> Result<(), String> {
    let [output] = args.as_slice() else {
        return Err("darwin-fixture-build requires OUTPUT".into());
    };
    let path = Path::new(output);
    if path.exists() {
        return Err(format!("{} already exists", path.display()));
    }
    let image = fixture();
    // Admit what we just wrote through the same reader a guest would use. A
    // builder that cannot satisfy the adapter is a defect in one of the two,
    // and the entry below is the adapter's reading, not the builder's claim.
    let plan = macho::inspect(&image).map_err(|e| format!("self-built fixture rejected: {e:?}"))?;
    let entry_address = match plan.entry() {
        entry_point::unix_thread {
            instruction_pointer,
            ..
        } => instruction_pointer,
        entry_point::main { .. } => return Err("fixture must use LC_UNIXTHREAD".into()),
    };
    fs::write(path, &image).map_err(|error| format!("write {}: {error}", path.display()))?;
    println!(
        r#"{{"scope":"host-generated-inert-darwin-fixture","executed":false,"admitted":false,"path":{},"bytes":{},"sha256":{},"entry":"0x{:x}","message_bytes":{},"apple_inputs":0}}"#,
        super::linux_process::quoted(&path.display().to_string()),
        image.len(),
        super::linux_process::quoted(&sha256(&image)?),
        entry_address,
        fixture_message.len(),
    );
    Ok(())
}

fn segments_json(plan: &macho::load_plan) -> String {
    let rows = plan
        .segments()
        .iter()
        .map(|entry| {
            format!(
                r#"{{"name":{},"vmaddr":"0x{:x}","vmsize":"0x{:x}","fileoff":{},"filesize":{},"maxprot":{},"initprot":{},"reservation":{}}}"#,
                super::linux_process::quoted(
                    core::str::from_utf8(entry.name.as_bytes()).unwrap_or("")
                ),
                entry.vm_address,
                entry.vm_size,
                entry.file_offset,
                entry.file_size,
                super::linux_process::quoted(&protection(entry.max_protection)),
                super::linux_process::quoted(&protection(entry.initial_protection)),
                entry.reservation(),
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("[{rows}]")
}

fn entry_json(plan: &macho::load_plan) -> String {
    match plan.entry() {
        entry_point::unix_thread {
            instruction_pointer,
            stack_pointer,
        } => format!(
            r#"{{"kind":"unixthread","rip":"0x{instruction_pointer:x}","rsp":"0x{stack_pointer:x}"}}"#
        ),
        entry_point::main {
            file_offset,
            stack_size,
        } => format!(
            r#"{{"kind":"main","file_offset":{file_offset},"stack_size":{stack_size},"resolved_by":"dynamic linker"}}"#
        ),
    }
}

/// Describe the table of contents of a universal archive. The archive is not
/// a program; it is a container holding one per architecture.
fn universal_json(archive: &universal::archive) -> String {
    let rows = archive
        .architectures()
        .iter()
        .map(|entry| {
            format!(
                r#"{{"cpu_type":"0x{:x}","cpu_subtype":"0x{:x}","offset":{},"size":{},"align":{}}}"#,
                entry.cpu_type, entry.cpu_subtype, entry.offset, entry.size, entry.align,
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"{{"wide":{},"selected":"x86_64","architectures":[{rows}]}}"#,
        archive.wide()
    )
}

/// A path or install name as the image states it. Reported, never resolved;
/// a name is a claim the image makes about itself, not a credential.
fn claimed_name(bytes: &[u8]) -> String {
    super::linux_process::quoted(&String::from_utf8_lossy(bytes))
}

/// What the image says about itself, for review. Absent commands report null
/// rather than a default, because "not stated" and "stated as zero" differ.
fn identity_json(image: &macho::image<'_>) -> Result<String, String> {
    let facts = identity::inspect(image).map_err(|e| format!("Darwin identity rejected: {e:?}"))?;
    let dylibs = facts
        .dylibs()
        .iter()
        .map(|name| claimed_name(name))
        .collect::<Vec<_>>()
        .join(",");
    let build = match facts.build() {
        Some(build) => format!(
            r#"{{"platform":{},"platform_name":{},"min_os":"{}.{}.{}","sdk":"{}.{}.{}","legacy_command":{}}}"#,
            build.platform,
            match identity::platform_name(build.platform) {
                Some(name) => super::linux_process::quoted(name),
                None => "null".to_string(),
            },
            build.min_os.major(),
            build.min_os.minor(),
            build.min_os.patch(),
            build.sdk.major(),
            build.sdk.minor(),
            build.sdk.patch(),
            build.legacy,
        ),
        None => "null".to_string(),
    };
    let uuid = match facts.uuid() {
        Some(bytes) => {
            let mut text = String::from("\"");
            for byte in bytes {
                text.push_str(&format!("{byte:02x}"));
            }
            text.push('"');
            text
        }
        None => "null".to_string(),
    };
    Ok(format!(
        r#"{{"dylinker":{},"install_name":{},"dylibs":[{dylibs}],"build":{build},"uuid":{uuid}}}"#,
        facts.dylinker().map_or("null".to_string(), claimed_name),
        facts
            .install_name()
            .map_or("null".to_string(), claimed_name),
    ))
}

pub(super) fn inspect_image(args: Vec<OsString>) -> Result<(), String> {
    let [program] = args.as_slice() else {
        return Err("darwin-image-inspect requires PROGRAM".into());
    };
    let path = Path::new(program);
    let file = super::linux_process::read_bounded(path, inspection_bytes)?;
    // A Darwin binary taken from install media is usually universal. Select the
    // one architecture this adapter admits and report what else was there, so a
    // reviewer sees the whole container and not only the part we read.
    let (container, bytes) = if universal::is_universal(&file) {
        let archive = universal::archive::parse(&file)
            .map_err(|e| format!("Darwin universal archive rejected: {e:?}"))?;
        let slice = archive
            .select(&file, cpu_type_x86_64)
            .map_err(|e| format!("Darwin universal archive rejected: {e:?}"))?;
        (universal_json(&archive), slice)
    } else {
        ("null".to_string(), file.as_slice())
    };
    let plan = macho::inspect(bytes).map_err(|e| format!("Darwin image rejected: {e:?}"))?;
    let stated = identity_json(
        &macho::image::parse(bytes).map_err(|e| format!("Darwin image rejected: {e:?}"))?,
    )?;
    let span = plan.virtual_span();
    println!(
        r#"{{"scope":"host-only-inert-darwin-image-plan","executed":false,"admitted":false,"universal":{container},"bytes":{},"sha256":{},"file_type":{},"cpu":"x86_64","position_independent":{},"requires_dylinker":{},"chained_fixups":{},"dylibs":{},"identity":{stated},"entry":{},"segments":{},"copied_bytes":{},"zeroed_bytes":{},"reserved_bytes":{},"span_low":"0x{:x}","span_high":"0x{:x}"}}"#,
        bytes.len(),
        super::linux_process::quoted(&sha256(bytes)?),
        plan.file_type(),
        plan.position_independent(),
        plan.requires_dylinker(),
        plan.chained_fixups(),
        plan.dylib_count(),
        entry_json(&plan),
        segments_json(&plan),
        plan.copied_bytes(),
        plan.zeroed_bytes(),
        plan.reserved_bytes(),
        span.map(|s| s.0).unwrap_or(0),
        span.map(|s| s.1).unwrap_or(0),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decode the `mov $imm32, %eax` that opens each trap sequence.
    fn selector_at(code: &[u8], at: usize) -> u64 {
        assert_eq!(code[at], 0xb8, "expected mov $imm32, %eax");
        u64::from(u32::from_le_bytes([
            code[at + 1],
            code[at + 2],
            code[at + 3],
            code[at + 4],
        ]))
    }

    #[test]
    fn the_fixture_is_byte_stable() {
        assert_eq!(fixture(), fixture());
    }

    #[test]
    fn the_fixture_satisfies_the_adapter_and_declares_no_foreign_input() {
        let image = fixture();
        let plan = macho::inspect(&image).unwrap();
        assert_eq!(plan.segments().len(), 2);
        assert!(!plan.requires_dylinker() && plan.dylib_count() == 0);
        // LC_UNIXTHREAD names an absolute address, so the image must not
        // claim to be position independent.
        assert!(!plan.position_independent());
        let text = plan.find_segment("__TEXT").unwrap();
        assert_eq!(text.file_size, image.len() as u64);
        assert!(text.executable() && !text.writable());
        assert_eq!(plan.reserved_bytes(), pagezero_bytes);
        assert!(plan.find_segment("__PAGEZERO").unwrap().reservation());
    }

    #[test]
    fn the_entry_lies_in_the_text_segment_just_past_the_load_commands() {
        let image = fixture();
        let plan = macho::inspect(&image).unwrap();
        let entry_point::unix_thread {
            instruction_pointer,
            ..
        } = plan.entry()
        else {
            panic!("fixture must use LC_UNIXTHREAD");
        };
        assert_eq!(instruction_pointer, text_base + 32 + 72 + 72 + 184);
        let text = plan.find_segment("__TEXT").unwrap();
        assert!(text.contains_address(instruction_pointer));
    }

    #[test]
    fn the_guest_checks_carry_and_both_registers_and_retries_with_the_original_arguments() {
        let code = fixture_code();
        assert_eq!(fixture().len(), 446);
        // Only the first write sets RSI and RDX. The retry proceeds directly
        // from MOV fd to STC and SYSCALL with the original pointer and count.
        assert_eq!(&code[10..13], &[0x48, 0x8d, 0x35]);
        assert_eq!(code[17], 0xba);
        assert_eq!(&code[18..22], &(fixture_message.len() as u32).to_le_bytes());
        assert_eq!(&code[33..37], &[0x48, 0x83, 0xfa, 10]); // cmpq $10, %rdx
        assert_eq!(&code[60..63], &[0x48, 0x85, 0xd2]); // testq %rdx, %rdx
        for (at, fd, resume, flags, carry_branch, result, rdx_branch) in [
            (0, u32::MAX, 25, 0xf8, 0x73, 9, 37),
            (39, 1, 52, 0xf9, 0x72, 10, 63),
        ] {
            let write = darwin_trap::classify(selector_at(&code, at)).unwrap();
            assert_eq!(write.class, darwin_trap::trap_class::unix);
            assert_eq!(write.number, darwin_trap::unix_number::write);
            assert_eq!(code[at + 5], 0xbf);
            assert_eq!(&code[at + 6..at + 10], &fd.to_le_bytes());
            assert_eq!(&code[resume - 3..resume], &[flags, 0x0f, 0x05]);
            assert_eq!(&code[resume + 2..resume + 6], &[0x48, 0x83, 0xf8, result]);
            for (branch, opcode) in [
                (resume, carry_branch),
                (resume + 6, 0x75),
                (rdx_branch, 0x75),
            ] {
                assert_eq!(code[branch], opcode);
                assert_eq!(branch as i32 + 2 + i32::from(code[branch + 1] as i8), 74);
            }
        }
        let exit = darwin_trap::classify(selector_at(&code, 65)).unwrap();
        assert_eq!(exit.class, darwin_trap::trap_class::unix);
        assert_eq!(exit.number, darwin_trap::unix_number::exit);
        assert_eq!(&code[70..74], &[0x31, 0xff, 0x0f, 0x05]);
        assert_eq!(&code[74..76], &[0x0f, 0x0b]);
    }

    #[test]
    fn the_rip_relative_displacement_lands_exactly_on_the_message() {
        let code = fixture_code();
        let lea = code
            .windows(3)
            .position(|bytes| bytes == [0x48, 0x8d, 0x35])
            .expect("a lea message(%rip), %rsi");
        let displacement =
            i32::from_le_bytes([code[lea + 3], code[lea + 4], code[lea + 5], code[lea + 6]]);
        // RIP points past the instruction when the displacement is applied.
        let target = (lea + 7) as i64 + i64::from(displacement);
        assert_eq!(&code[target as usize..], fixture_message);
    }

    #[test]
    fn protection_renders_the_way_an_independent_reader_prints_it() {
        assert_eq!(protection(0), "---");
        assert_eq!(protection(vm_prot_read | vm_prot_execute), "r-x");
        assert_eq!(protection(vm_prot_read | macho::vm_prot_write), "rw-");
        assert_eq!(
            protection(vm_prot_read | macho::vm_prot_write | vm_prot_execute),
            "rwx"
        );
    }
}
