#![allow(non_camel_case_types, non_upper_case_globals)]

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitCode, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const sector_size: u64 = 512;
const disk_size: u64 = 16 * 1024 * 1024;
const manifest_lba: u64 = 1;
const stage_2_lba: u64 = 2;
const manifest_magic: [u8; 8] = *b"THRESHLD";
const manifest_version: u32 = 1;
const manifest_size: usize = 96;
const manifest_hash_offset: usize = 16;
const manifest_hashed_offset: usize = 20;
const manifest_sector_size: usize = sector_size as usize;
const stage_2_load_address: u32 = 0x0001_0000;
const maximum_stage_2_sectors: u32 = 127;
const kernel_staging_address: u32 = 0x0003_0000;
const kernel_staging_capacity: u32 = 0x0006_0000;
const kernel_load_address: u32 = 0x0010_0000;
const maximum_kernel_memory_size: u32 = 0x0400_0000;
const fnv_offset_basis: u32 = 0x811c_9dc5;
const fnv_prime: u32 = 0x0100_0193;
const ready_event: &str = r#""event":"boot.ready""#;
const fault_path_ready_event: &str = r#""event":"kernel.fault_path.ready""#;
const fault_test_passed_event: &str =
    r#""event":"kernel.fault_test.passed","level":"info","vector":6,"kind":"invalid_opcode""#;
const bootstrap_shell_ready_event: &str = r#""event":"bootstrap_shell.ready""#;
const bootstrap_shell_version_event: &str = r#""event":"bootstrap_shell.command.completed","level":"info","sequence":1,"kind":"version","status":"ok""#;
const bootstrap_shell_echo_event: &str = r#""event":"bootstrap_shell.command.completed","level":"info","sequence":2,"kind":"echo","status":"ok""#;
const bootstrap_shell_unknown_event: &str = r#""event":"bootstrap_shell.command.completed","level":"info","sequence":3,"kind":"unknown","status":"unknown_command""#;
const bootstrap_shell_final_prompt_event: &str =
    r#""event":"bootstrap_shell.prompt","level":"debug","after_sequence":3"#;
const privacy_probe: &str = "privateprobe";
const qemu_success_status: i32 = 33;
const smoke_timeout: Duration = Duration::from_secs(15);

#[derive(Clone, Copy)]
struct image_extent {
    file_size: u32,
    sector_count: u32,
    hash: u32,
}

struct threshold_manifest {
    stage_2: image_extent,
    kernel: image_extent,
    kernel_memory_size: u32,
    kernel_entry_address: u32,
}

impl threshold_manifest {
    fn encode(&self) -> [u8; manifest_sector_size] {
        let mut bytes = [0u8; manifest_sector_size];
        bytes[0..8].copy_from_slice(&manifest_magic);
        write_u32(&mut bytes, 8, manifest_version);
        write_u32(&mut bytes, 12, manifest_size as u32);
        write_u32(&mut bytes, 20, 0);
        write_u64(&mut bytes, 24, stage_2_lba);
        write_u32(&mut bytes, 32, self.stage_2.file_size);
        write_u32(&mut bytes, 36, self.stage_2.sector_count);
        write_u32(&mut bytes, 40, stage_2_load_address);
        write_u32(&mut bytes, 44, stage_2_load_address);
        write_u32(&mut bytes, 48, self.stage_2.hash);
        write_u32(&mut bytes, 52, 0);

        let kernel_lba = stage_2_lba + u64::from(self.stage_2.sector_count);
        write_u64(&mut bytes, 56, kernel_lba);
        write_u32(&mut bytes, 64, self.kernel.file_size);
        write_u32(&mut bytes, 68, self.kernel_memory_size);
        write_u32(&mut bytes, 72, self.kernel.sector_count);
        write_u32(&mut bytes, 76, kernel_staging_address);
        write_u32(&mut bytes, 80, kernel_load_address);
        write_u32(&mut bytes, 84, self.kernel_entry_address);
        write_u32(&mut bytes, 88, self.kernel.hash);
        write_u32(&mut bytes, 92, 0);

        let manifest_hash = fnv_1a(&bytes[manifest_hashed_offset..manifest_size]);
        write_u32(&mut bytes, manifest_hash_offset, manifest_hash);
        bytes
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("xtask: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut arguments = env::args_os().skip(1);
    match arguments.next().as_deref().and_then(OsStr::to_str) {
        Some("image") => {
            reject_extra_arguments(arguments)?;
            let image = build_image(&[])?;
            println!("boot image: {}", image.display());
            Ok(())
        }
        Some("qemu") => {
            reject_extra_arguments(arguments)?;
            let image = build_image(&[])?;
            run_qemu(&image, false)
        }
        Some("smoke") => {
            reject_extra_arguments(arguments)?;
            let image = build_image(&["smoke_test"])?;
            run_qemu(&image, true)
        }
        Some("fault-smoke") => {
            reject_extra_arguments(arguments)?;
            let image = build_image(&["fault_test"])?;
            run_qemu_fault_smoke(&image)
        }
        Some("shell-smoke") => {
            reject_extra_arguments(arguments)?;
            let image = build_image(&[])?;
            run_qemu_shell_smoke(&image)
        }
        Some("help" | "-h" | "--help") | None => {
            print_help();
            Ok(())
        }
        Some(command) => Err(format!(
            "unknown command `{command}`; run `cargo xtask --help` for usage"
        )),
    }
}

fn build_image(kernel_features: &[&str]) -> Result<PathBuf, String> {
    let root = repository_root()?;
    let build = root.join("build");
    fs::create_dir_all(&build).map_err(|error| format!("create {}: {error}", build.display()))?;

    build_kernel(&root, kernel_features)?;
    let kernel_elf = link_kernel(&root, &build)?;
    let kernel = binary_from_elf(&root, &kernel_elf, &build.join("kernel.bin"))?;
    let kernel_extent = inspect_extent(&kernel, kernel_staging_capacity, "kernel")?;
    let kernel_entry = symbol_u32(&root, &kernel_elf, "kernel_main")?;
    let kernel_image_start = symbol_u32(&root, &kernel_elf, "kernel_image_start")?;
    let kernel_file_end = symbol_u32(&root, &kernel_elf, "kernel_file_end")?;
    let kernel_memory_end = symbol_u32(&root, &kernel_elf, "kernel_memory_end")?;
    if kernel_image_start != kernel_load_address
        || kernel_file_end.checked_sub(kernel_image_start) != Some(kernel_extent.file_size)
    {
        return Err("linked kernel file extent does not match its flat binary".into());
    }
    let kernel_memory_size = kernel_memory_end
        .checked_sub(kernel_image_start)
        .ok_or_else(|| "linked kernel memory extent is inverted".to_string())?;
    if kernel_memory_size < kernel_extent.file_size
        || kernel_memory_size > maximum_kernel_memory_size
        || !(kernel_image_start..kernel_file_end).contains(&kernel_entry)
    {
        return Err("linked kernel addresses violate the Threshold manifest contract".into());
    }

    let stage_2_elf = link_stage_2(&root, &build)?;
    let stage_2 = binary_from_elf(&root, &stage_2_elf, &build.join("threshold_stage_2.bin"))?;
    let stage_2_extent = inspect_extent(
        &stage_2,
        maximum_stage_2_sectors * sector_size as u32,
        "Threshold stage 2",
    )?;
    let threshold_entry = symbol_u32(&root, &stage_2_elf, "threshold_entry")?;
    let threshold_image_start = symbol_u32(&root, &stage_2_elf, "threshold_image_start")?;
    let threshold_file_end = symbol_u32(&root, &stage_2_elf, "threshold_file_end")?;
    if threshold_entry != stage_2_load_address
        || threshold_image_start != stage_2_load_address
        || threshold_file_end.checked_sub(threshold_image_start) != Some(stage_2_extent.file_size)
    {
        return Err("linked stage-2 extent does not match its flat binary".into());
    }

    let manifest = threshold_manifest {
        stage_2: stage_2_extent,
        kernel: kernel_extent,
        kernel_memory_size,
        kernel_entry_address: kernel_entry,
    }
    .encode();
    let manifest_path = build.join("threshold_manifest.bin");
    fs::write(&manifest_path, manifest)
        .map_err(|error| format!("write {}: {error}", manifest_path.display()))?;

    let stage_1 = build_stage_1(&root, &build)?;
    let image = build.join("anomalous.img");
    assemble_raw_disk(&stage_1, &manifest_path, &stage_2, &kernel, &image)?;
    Ok(image)
}

fn build_kernel(root: &Path, kernel_features: &[&str]) -> Result<(), String> {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let mut arguments = vec![
        OsString::from("build"),
        OsString::from("-Z"),
        OsString::from("build-std=core,compiler_builtins"),
        OsString::from("-Z"),
        OsString::from("build-std-features=compiler-builtins-mem"),
        OsString::from("--release"),
        OsString::from("--package"),
        OsString::from("kernel"),
        OsString::from("--target"),
        OsString::from("x86_64-unknown-none"),
        OsString::from("--locked"),
        OsString::from("--no-default-features"),
    ];
    if !kernel_features.is_empty() {
        arguments.push(OsString::from("--features"));
        arguments.push(OsString::from(kernel_features.join(",")));
    }
    run_checked(root, cargo, arguments)
}

fn link_kernel(root: &Path, build: &Path) -> Result<PathBuf, String> {
    let kernel_archive = root.join("target/x86_64-unknown-none/release/libanomalous_kernel.a");
    let kernel_linker = root.join("boot/threshold/x86_64/kernel.ld");
    let kernel_elf = build.join("kernel.elf");
    run_checked(
        root,
        "ld",
        [
            OsString::from("--build-id=none"),
            OsString::from("--fatal-warnings"),
            OsString::from("--orphan-handling=error"),
            OsString::from("--undefined=kernel_main"),
            OsString::from("-z"),
            OsString::from("max-page-size=0x1000"),
            OsString::from("-T"),
            kernel_linker.into_os_string(),
            OsString::from("-o"),
            kernel_elf.clone().into_os_string(),
            kernel_archive.into_os_string(),
        ],
    )?;
    let kernel_debug = build.join("kernel.debug");
    run_checked(
        root,
        "objcopy",
        [
            OsString::from("--only-keep-debug"),
            kernel_elf.clone().into_os_string(),
            kernel_debug.into_os_string(),
        ],
    )?;
    Ok(kernel_elf)
}

fn link_stage_2(root: &Path, build: &Path) -> Result<PathBuf, String> {
    let threshold_root = root.join("boot/threshold/x86_64");
    let stage_2_object = build.join("threshold_stage_2.o");
    run_checked(
        root,
        "as",
        [
            OsString::from("--64"),
            OsString::from("-g"),
            OsString::from("-o"),
            stage_2_object.clone().into_os_string(),
            threshold_root.join("stage_2.S").into_os_string(),
        ],
    )?;

    let stage_2_elf = build.join("threshold_stage_2.elf");
    run_checked(
        root,
        "ld",
        [
            OsString::from("--build-id=none"),
            OsString::from("--fatal-warnings"),
            OsString::from("--orphan-handling=error"),
            OsString::from("-z"),
            OsString::from("max-page-size=0x1000"),
            OsString::from("-T"),
            threshold_root.join("stage_2.ld").into_os_string(),
            OsString::from("-o"),
            stage_2_elf.clone().into_os_string(),
            stage_2_object.into_os_string(),
        ],
    )?;
    Ok(stage_2_elf)
}

fn build_stage_1(root: &Path, build: &Path) -> Result<PathBuf, String> {
    let threshold_root = root.join("boot/threshold/x86_64");
    let stage_1_object = build.join("threshold_stage_1.o");
    run_checked(
        root,
        "as",
        [
            OsString::from("--32"),
            OsString::from("-g"),
            OsString::from("-o"),
            stage_1_object.clone().into_os_string(),
            threshold_root.join("stage_1.S").into_os_string(),
        ],
    )?;

    let stage_1_elf = build.join("threshold_stage_1.elf");
    run_checked(
        root,
        "ld",
        [
            OsString::from("-m"),
            OsString::from("elf_i386"),
            OsString::from("--build-id=none"),
            OsString::from("--fatal-warnings"),
            OsString::from("--orphan-handling=error"),
            OsString::from("-T"),
            threshold_root.join("stage_1.ld").into_os_string(),
            OsString::from("-o"),
            stage_1_elf.clone().into_os_string(),
            stage_1_object.into_os_string(),
        ],
    )?;

    let stage_1 = build.join("threshold_stage_1.bin");
    binary_from_elf(root, &stage_1_elf, &stage_1)
}

fn binary_from_elf(root: &Path, elf: &Path, binary: &Path) -> Result<PathBuf, String> {
    run_checked(
        root,
        "objcopy",
        [
            OsString::from("-O"),
            OsString::from("binary"),
            elf.to_path_buf().into_os_string(),
            binary.to_path_buf().into_os_string(),
        ],
    )?;
    Ok(binary.to_path_buf())
}

fn inspect_extent(path: &Path, maximum_size: u32, label: &str) -> Result<image_extent, String> {
    let bytes = fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let file_size =
        u32::try_from(bytes.len()).map_err(|_| format!("{label} is larger than 4 GiB"))?;
    if file_size == 0 || file_size > maximum_size {
        return Err(format!(
            "{label} is {file_size} bytes; the supported range is 1..={maximum_size}"
        ));
    }
    let sector_count = file_size.div_ceil(sector_size as u32);
    Ok(image_extent {
        file_size,
        sector_count,
        hash: fnv_1a(&bytes),
    })
}

fn symbol_u32(root: &Path, elf: &Path, name: &str) -> Result<u32, String> {
    let output = run_output_checked(
        root,
        "nm",
        [
            OsString::from("--defined-only"),
            OsString::from("--format=posix"),
            elf.to_path_buf().into_os_string(),
        ],
    )?;
    let listing = String::from_utf8(output)
        .map_err(|error| format!("nm output for {} is not UTF-8: {error}", elf.display()))?;
    for line in listing.lines() {
        let mut fields = line.split_whitespace();
        if fields.next() == Some(name) {
            let _kind = fields.next();
            let value = fields
                .next()
                .ok_or_else(|| format!("nm omitted the value for symbol {name}"))?;
            let address = u64::from_str_radix(value, 16)
                .map_err(|error| format!("parse address of symbol {name}: {error}"))?;
            return u32::try_from(address)
                .map_err(|_| format!("symbol {name} lies above the 32-bit bootstrap map"));
        }
    }
    Err(format!("symbol {name} is missing from {}", elf.display()))
}

fn assemble_raw_disk(
    stage_1: &Path,
    manifest: &Path,
    stage_2: &Path,
    kernel: &Path,
    image_path: &Path,
) -> Result<(), String> {
    let boot_sector =
        fs::read(stage_1).map_err(|error| format!("read {}: {error}", stage_1.display()))?;
    if boot_sector.len() != sector_size as usize {
        return Err(format!(
            "{} is {} bytes; expected one 512-byte sector",
            stage_1.display(),
            boot_sector.len()
        ));
    }
    if boot_sector[510..] != [0x55, 0xaa] {
        return Err("Threshold stage 1 is missing the BIOS boot signature".into());
    }

    let manifest_bytes =
        fs::read(manifest).map_err(|error| format!("read {}: {error}", manifest.display()))?;
    if manifest_bytes.len() != manifest_sector_size {
        return Err("Threshold manifest must occupy exactly one sector".into());
    }
    let stage_2_bytes =
        fs::read(stage_2).map_err(|error| format!("read {}: {error}", stage_2.display()))?;
    let kernel_bytes =
        fs::read(kernel).map_err(|error| format!("read {}: {error}", kernel.display()))?;
    let stage_2_sectors = (stage_2_bytes.len() as u64).div_ceil(sector_size);
    let kernel_lba = stage_2_lba + stage_2_sectors;
    let kernel_end = kernel_lba
        .checked_mul(sector_size)
        .and_then(|offset| offset.checked_add(kernel_bytes.len() as u64))
        .ok_or_else(|| "Threshold disk layout overflowed".to_string())?;
    if kernel_end > disk_size {
        return Err(format!(
            "Threshold image content ends at byte {kernel_end}; disk size is {disk_size}"
        ));
    }

    let mut image = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(image_path)
        .map_err(|error| format!("create {}: {error}", image_path.display()))?;
    image
        .set_len(disk_size)
        .and_then(|()| image.seek(SeekFrom::Start(0)).map(|_| ()))
        .and_then(|()| image.write_all(&boot_sector))
        .and_then(|()| {
            image
                .seek(SeekFrom::Start(manifest_lba * sector_size))
                .map(|_| ())
        })
        .and_then(|()| image.write_all(&manifest_bytes))
        .and_then(|()| {
            image
                .seek(SeekFrom::Start(stage_2_lba * sector_size))
                .map(|_| ())
        })
        .and_then(|()| image.write_all(&stage_2_bytes))
        .and_then(|()| {
            image
                .seek(SeekFrom::Start(kernel_lba * sector_size))
                .map(|_| ())
        })
        .and_then(|()| image.write_all(&kernel_bytes))
        .and_then(|()| image.sync_all())
        .map_err(|error| format!("write {}: {error}", image_path.display()))?;
    Ok(())
}

fn run_qemu(image: &Path, smoke_test: bool) -> Result<(), String> {
    let mut command = qemu_command(image)?;

    if smoke_test {
        command
            .arg("-display")
            .arg("none")
            .arg("-monitor")
            .arg("none")
            .arg("-device")
            .arg("isa-debug-exit,iobase=0xf4,iosize=0x04");
        run_qemu_smoke(command, smoke_timeout, &[ready_event])
    } else {
        command
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        let status = command
            .status()
            .map_err(|error| format!("launch QEMU: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("QEMU exited with {status}"))
        }
    }
}

fn run_qemu_fault_smoke(image: &Path) -> Result<(), String> {
    let mut command = qemu_command(image)?;
    command
        .arg("-display")
        .arg("none")
        .arg("-monitor")
        .arg("none")
        .arg("-device")
        .arg("isa-debug-exit,iobase=0xf4,iosize=0x04");
    run_qemu_smoke(
        command,
        smoke_timeout,
        &[ready_event, fault_path_ready_event, fault_test_passed_event],
    )
}

fn qemu_command(image: &Path) -> Result<Command, String> {
    let root = repository_root()?;
    let mut command = Command::new("qemu-system-x86_64");
    command
        .current_dir(root)
        .arg("-machine")
        .arg("q35")
        .arg("-m")
        .arg("256M")
        .arg("-drive")
        .arg(format!("format=raw,file={}", image.display()))
        .arg("-no-reboot")
        .arg("-no-shutdown")
        .arg("-serial")
        .arg("stdio");
    Ok(command)
}

fn run_qemu_shell_smoke(image: &Path) -> Result<(), String> {
    let root = repository_root()?;
    let serial_log = root.join("build/qemu_shell.log");
    match fs::remove_file(&serial_log) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("remove {}: {error}", serial_log.display())),
    }

    let mut child = Command::new("qemu-system-x86_64")
        .current_dir(&root)
        .arg("-machine")
        .arg("q35")
        .arg("-m")
        .arg("256M")
        .arg("-drive")
        .arg(format!("format=raw,file={}", image.display()))
        .arg("-no-reboot")
        .arg("-no-shutdown")
        .arg("-display")
        .arg("none")
        .arg("-serial")
        .arg(format!("file:{}", serial_log.display()))
        .arg("-monitor")
        .arg("stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("launch QEMU shell smoke test: {error}"))?;
    let result = exercise_bootstrap_shell(&mut child, &serial_log);
    let _ = child.kill();
    let status = child
        .wait()
        .map_err(|error| format!("reap QEMU shell smoke test: {error}"))?;
    let mut stderr = Vec::new();
    if let Some(mut stream) = child.stderr.take() {
        stream
            .read_to_end(&mut stderr)
            .map_err(|error| format!("read QEMU shell smoke stderr: {error}"))?;
    }
    let transcript = fs::read_to_string(&serial_log)
        .map_err(|error| format!("read {}: {error}", serial_log.display()))?;
    print!("{transcript}");
    let result = result.and_then(|()| {
        if transcript.contains(privacy_probe) {
            Err("bootstrap shell leaked command text into structured serial events".into())
        } else {
            Ok(())
        }
    });

    result.map_err(|message| {
        format!(
            "{message} (QEMU status: {status}; stderr: {})",
            String::from_utf8_lossy(&stderr).trim()
        )
    })
}

fn exercise_bootstrap_shell(child: &mut Child, serial_log: &Path) -> Result<(), String> {
    let deadline = Instant::now() + smoke_timeout;
    wait_for_serial_event(child, serial_log, bootstrap_shell_ready_event, deadline)?;
    let mut monitor = child
        .stdin
        .take()
        .ok_or_else(|| "capture QEMU monitor input".to_string())?;

    type_monitor_line(&mut monitor, "version")?;
    wait_for_serial_event(child, serial_log, bootstrap_shell_version_event, deadline)?;
    type_monitor_line(&mut monitor, &format!("echo {privacy_probe}"))?;
    wait_for_serial_event(child, serial_log, bootstrap_shell_echo_event, deadline)?;
    type_monitor_line(&mut monitor, privacy_probe)?;
    wait_for_serial_event(child, serial_log, bootstrap_shell_unknown_event, deadline)?;
    let transcript = wait_for_serial_event(
        child,
        serial_log,
        bootstrap_shell_final_prompt_event,
        deadline,
    )?;
    ensure_child_running(child)?;
    if transcript.contains(privacy_probe) {
        return Err("bootstrap shell leaked command text before the final prompt".into());
    }
    Ok(())
}

fn ensure_child_running(child: &mut Child) -> Result<(), String> {
    if let Some(status) = child
        .try_wait()
        .map_err(|error| format!("poll QEMU shell smoke test: {error}"))?
    {
        Err(format!("QEMU exited unexpectedly with {status}"))
    } else {
        Ok(())
    }
}

fn wait_for_serial_event(
    child: &mut Child,
    serial_log: &Path,
    event: &str,
    deadline: Instant,
) -> Result<String, String> {
    loop {
        ensure_child_running(child)?;
        let transcript = match fs::read_to_string(serial_log) {
            Ok(transcript) => transcript,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(format!("read {}: {error}", serial_log.display())),
        };
        if transcript.contains(event) {
            return Ok(transcript);
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "QEMU shell smoke test exceeded its {}-second deadline waiting for `{event}`",
                smoke_timeout.as_secs_f64()
            ));
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn type_monitor_line(monitor: &mut ChildStdin, line: &str) -> Result<(), String> {
    for byte in line.bytes() {
        let key = match byte {
            b'a'..=b'z' | b'0'..=b'9' => char::from(byte).to_string(),
            b' ' => "spc".to_string(),
            _ => return Err(format!("unsupported shell-smoke input byte {byte:#04x}")),
        };
        writeln!(monitor, "sendkey {key} 1")
            .map_err(|error| format!("write QEMU monitor key: {error}"))?;
        monitor
            .flush()
            .map_err(|error| format!("flush QEMU monitor key: {error}"))?;
        thread::sleep(Duration::from_millis(3));
    }
    writeln!(monitor, "sendkey ret 1")
        .and_then(|()| monitor.flush())
        .map_err(|error| format!("submit QEMU monitor line: {error}"))
}

fn run_qemu_smoke(
    mut command: Command,
    timeout: Duration,
    required_events: &[&str],
) -> Result<(), String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("launch QEMU: {error}"))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "capture QEMU stdout".to_string())?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| "capture QEMU stderr".to_string())?;
    let stdout_reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).map(|_| bytes)
    });
    let stderr_reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        stderr.read_to_end(&mut bytes).map(|_| bytes)
    });

    let started = Instant::now();
    let (status, timed_out) = loop {
        match child.try_wait() {
            Ok(Some(status)) => break (status, false),
            Ok(None) if started.elapsed() < timeout => {
                thread::sleep(Duration::from_millis(10));
            }
            Ok(None) => {
                let _ = child.kill();
                let status = child
                    .wait()
                    .map_err(|error| format!("reap timed-out QEMU: {error}"))?;
                break (status, true);
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("wait for QEMU: {error}"));
            }
        }
    };

    let mut bytes = stdout_reader
        .join()
        .map_err(|_| "QEMU stdout reader panicked".to_string())?
        .map_err(|error| format!("read QEMU stdout: {error}"))?;
    bytes.extend(
        stderr_reader
            .join()
            .map_err(|_| "QEMU stderr reader panicked".to_string())?
            .map_err(|error| format!("read QEMU stderr: {error}"))?,
    );
    let transcript = String::from_utf8_lossy(&bytes);
    print!("{transcript}");
    if timed_out {
        return Err(format!(
            "QEMU smoke test exceeded its {}-second deadline",
            timeout.as_secs_f64()
        ));
    }
    verify_smoke_output(status, &transcript, required_events)
}

fn verify_smoke_output(
    status: ExitStatus,
    transcript: &str,
    required_events: &[&str],
) -> Result<(), String> {
    if status.code() != Some(qemu_success_status) {
        return Err(format!(
            "QEMU did not report kernel success (process status: {:?})",
            status.code()
        ));
    }
    for event in required_events {
        if !transcript.contains(event) {
            return Err(format!(
                "serial transcript did not contain required event `{event}`"
            ));
        }
    }
    Ok(())
}

fn fnv_1a(bytes: &[u8]) -> u32 {
    let mut hash = fnv_offset_basis;
    for byte in bytes {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(fnv_prime);
    }
    hash
}

fn write_u32(target: &mut [u8], offset: usize, value: u32) {
    target[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_u64(target: &mut [u8], offset: usize, value: u64) {
    target[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

fn run_checked<I, S>(directory: &Path, program: S, arguments: I) -> Result<(), String>
where
    I: IntoIterator<Item = OsString>,
    S: AsRef<OsStr>,
{
    let program = program.as_ref();
    let status = Command::new(program)
        .current_dir(directory)
        .args(arguments)
        .env("SOURCE_DATE_EPOCH", "0")
        .status()
        .map_err(|error| format!("launch {}: {error}", program.to_string_lossy()))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{} exited with {status}",
            program.to_string_lossy()
        ))
    }
}

fn run_output_checked<I, S>(directory: &Path, program: S, arguments: I) -> Result<Vec<u8>, String>
where
    I: IntoIterator<Item = OsString>,
    S: AsRef<OsStr>,
{
    let program = program.as_ref();
    let output = Command::new(program)
        .current_dir(directory)
        .args(arguments)
        .env("SOURCE_DATE_EPOCH", "0")
        .output()
        .map_err(|error| format!("launch {}: {error}", program.to_string_lossy()))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(format!(
            "{} exited with {}: {}",
            program.to_string_lossy(),
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

fn repository_root() -> Result<PathBuf, String> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| "cannot locate repository root from xtask manifest".into())
}

fn reject_extra_arguments(mut arguments: impl Iterator<Item = OsString>) -> Result<(), String> {
    match arguments.next() {
        Some(value) => Err(format!("unexpected argument `{}`", value.to_string_lossy())),
        None => Ok(()),
    }
}

fn print_help() {
    println!(
        "Anomalous development tasks\n\n\
Usage:\n\
  cargo xtask image        build a normal bootable raw disk\n\
  cargo xtask qemu         boot the normal image interactively in QEMU\n\
  cargo xtask smoke        build a test-only image and require boot.ready\n\
  cargo xtask fault-smoke  trigger and require an attributed invalid opcode\n\
  cargo xtask shell-smoke  inject commands and verify the bootstrap shell"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_1a_matches_reference_vectors() {
        assert_eq!(fnv_1a(b""), 0x811c_9dc5);
        assert_eq!(fnv_1a(b"a"), 0xe40c_292c);
        assert_eq!(fnv_1a(b"foobar"), 0xbf9c_f968);
    }

    #[test]
    fn manifest_hash_covers_every_payload_field() {
        let manifest = threshold_manifest {
            stage_2: image_extent {
                file_size: 1024,
                sector_count: 2,
                hash: 0x1122_3344,
            },
            kernel: image_extent {
                file_size: 4096,
                sector_count: 8,
                hash: 0x5566_7788,
            },
            kernel_memory_size: 8192,
            kernel_entry_address: kernel_load_address,
        }
        .encode();
        assert_eq!(&manifest[0..8], &manifest_magic);
        let stored_hash = u32::from_le_bytes(
            manifest[manifest_hash_offset..manifest_hash_offset + 4]
                .try_into()
                .expect("fixed hash field"),
        );
        assert_eq!(
            stored_hash,
            fnv_1a(&manifest[manifest_hashed_offset..manifest_size])
        );
        assert!(manifest[manifest_size..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn smoke_runner_reaps_a_stalled_process() {
        let mut command = Command::new("/bin/sleep");
        command.arg("10");
        let started = Instant::now();
        let error = run_qemu_smoke(command, Duration::from_millis(25), &[ready_event])
            .expect_err("sleep must exceed the smoke deadline");
        assert!(error.contains("deadline"));
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
