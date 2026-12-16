//! The freestanding artifact reads only a package, limits, ceiling and optional
//! snapshot. Compare its complete output and accounting in the host process.
use super::*;

const binary: &str = "desktop-preferences-probe";
const page: u64 = 4096;
const arena_base: u64 = 0xa04000;
const arena_bytes: u64 = 320 * page;
const stack_bytes: u64 = 256 * page;
const header_bytes: usize = 40;

pub(super) fn build() -> Result<PathBuf, String> {
    if !cfg!(all(target_arch = "x86_64", target_os = "linux")) {
        return Err("the freestanding probe transport needs an x86-64 Linux host".into());
    }
    let root = repository_root()?;
    elf_application_artifact::build_vessel(&root, binary, Some("probe"), None)?;
    let path = root.join("target/x86_64-unknown-none/release").join(binary);
    let bytes = fs::read(&path).map_err(|e| format!("read desktop probe: {e}"))?;
    let rx = inspect(&parse_elf64(&bytes)?)?;
    println!(
        "freestanding desktop probe uses {rx} RX bytes ({} pages)",
        rx.div_ceil(page)
    );
    Ok(path)
}

fn inspect(elf: &parsed_elf64) -> Result<u64, String> {
    let [image, arena, stack, host_stack] = elf.program_headers.as_slice() else {
        return Err("unexpected desktop probe segment count".into());
    };
    let storage = |p: &elf64_program_header, base, size| {
        p.kind == 1
            && p.flags == 6
            && p.file_size == 0
            && p.memory_size == size
            && p.virtual_address == base
            && p.alignment == page
            && p.offset.is_multiple_of(page)
    };
    ensure(
        elf.kind == 2
            && elf.machine == 62
            && elf.entry == 0x400000
            && image.virtual_address == elf.entry
            && image.flags == 5
            && image.kind == 1
            && image.file_size == image.memory_size
            && image.file_size != 0
            && image.memory_size <= arena_base - page - elf.entry
            && image.alignment == page
            && image.offset.is_multiple_of(page)
            && storage(arena, arena_base, arena_bytes)
            && storage(stack, arena_base + arena_bytes + page, stack_bytes)
            && host_stack.kind == 0x6474_e551
            && host_stack.flags == 6,
        "desktop probe lost its isolated image, guarded arena or stack",
    )?;
    Ok(image.file_size)
}

struct receipt {
    // status, instructions, source line, reads, writes, body length
    effects: [u32; 6],
    body: Vec<u8>,
    stack_touched: u32,
    workspaces: [u32; 3],
}

fn decode(bytes: &[u8]) -> Result<receipt, String> {
    let (header, body) = bytes
        .split_at_checked(header_bytes)
        .ok_or("short desktop probe report")?;
    let fields: [u32; 10] =
        std::array::from_fn(|i| u32::from_le_bytes(header[i * 4..i * 4 + 4].try_into().unwrap()));
    let [
        status,
        instructions,
        line,
        reads,
        writes,
        length,
        validation,
        execution,
        used,
        touched,
    ] = fields;
    let reserved = (desktop::maximum_image_bytes as u64)
        + 2 * page
        + u64::from(validation)
        + u64::from(execution);
    ensure(
        used as u64 == reserved
            && reserved <= arena_bytes
            && status <= 7
            && reads <= 1
            && instructions <= flow::maximum_steps as u32
            && validation > 0
            && execution > 0
            && touched > 0
            && u64::from(touched) < stack_bytes
            && touched.is_multiple_of(8)
            && body.len() == length as usize
            && body.len() <= flow::maximum_preference_output_bytes
            && if status == 0 {
                reads == 1 && writes == 1 && length != 0
            } else {
                writes == 0 && length == 0
            },
        "desktop probe reported invalid resources or partial output",
    )?;
    Ok(receipt {
        effects: [status, instructions, line, reads, writes, length],
        body: body.to_vec(),
        stack_touched: touched,
        workspaces: [validation, execution, used],
    })
}

fn run(
    path: &Path,
    image: &[u8],
    contents: Result<Option<&[u8]>, service_error>,
    budget: limits,
    ceiling: u64,
) -> Result<receipt, String> {
    let (length, state) = match contents {
        Ok(Some(bytes)) => (bytes.len() as u32, bytes),
        Ok(None) => (u32::MAX, &[][..]),
        Err(_) => (u32::MAX - 1, &[][..]),
    };
    let mut request = Vec::with_capacity(24 + image.len() + state.len());
    for field in [
        image.len() as u32,
        length,
        budget.instructions as u32,
        budget.output_bytes as u32,
    ] {
        request.extend_from_slice(&field.to_le_bytes());
    }
    request.extend_from_slice(&ceiling.to_le_bytes());
    request.extend_from_slice(image);
    request.extend_from_slice(state);
    let mut child = Command::new(path)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("start freestanding desktop probe: {e}"))?;
    // A package exceeds pipe capacity. Keep a deadline even if the child
    // stops consuming stdin. The complete valid reply fits in one pipe page.
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut stdin = child.stdin.take().unwrap();
    let writer = thread::spawn(move || stdin.write_all(&request));
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(2)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(match result {
                    Err(e) => format!("wait for desktop probe: {e}"),
                    _ => "desktop probe timed out".into(),
                });
            }
        }
    };
    let sent = writer.join().map_err(|_| "desktop probe writer panicked")?;
    let status = status?;
    ensure(
        status.success(),
        format!("desktop probe failed with {status}"),
    )?;
    sent.map_err(|e| format!("write desktop probe request: {e}"))?;
    let mut output = Vec::new();
    child
        .stdout
        .take()
        .unwrap()
        .take((header_bytes + flow::maximum_preference_output_bytes + 1) as u64)
        .read_to_end(&mut output)
        .map_err(|e| format!("read desktop probe: {e}"))?;
    decode(&output)
}

pub(super) fn denied(path: &Path, image: &[u8], ceiling: u64) -> Result<(), String> {
    let budget = limits {
        output_bytes: flow::maximum_preference_output_bytes,
        ..limits::default()
    };
    let report = run(path, image, Ok(None), budget, ceiling)?;
    ensure(
        report.effects == [5, 0, 0, 0, 0, 0],
        format!("freestanding admission accepted ceiling {ceiling:#x}"),
    )
}

pub(super) fn compare(
    path: &Path,
    image: &[u8],
    test: &case<'_>,
    reference: anomalous_program_executor::execution,
) -> Result<(), String> {
    let report = run(path, image, test.contents, test.budget, required)?;
    let status = match reference.outcome {
        Ok(0) => 0,
        Err(execution_error::output_limit) => 1,
        Err(execution_error::instruction_limit) => 2,
        Err(execution_error::service) => 3,
        Err(execution_error::invalid_limits) => 4,
        _ => return Err("unexpected desktop reference outcome".into()),
    };
    let expected = [
        status,
        reference.statistics.instructions as u32,
        reference.line as u32,
        test.reads as u32,
        reference.statistics.console_calls as u32,
        reference.statistics.output_bytes as u32,
    ];
    ensure(
        report.effects == expected && report.body == test.expected.unwrap_or_default(),
        format!(
            "freestanding desktop {} disagreed with host or Linux",
            test.name
        ),
    )?;
    if test.name == "absent" {
        let [validation, execution, used] = report.workspaces;
        println!(
            "freestanding validation={validation}, execution={execution}, arena={used}/{arena_bytes} bytes"
        );
    }
    println!(
        "freestanding desktop {} matched, stack touched {} bytes",
        test.name, report.stack_touched
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_reject_partial_output_and_inconsistent_resource_counts() {
        let mut report = [0_u32, 844, 12, 1, 1, 1, 748048, 330736, 1284256, 864992]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        report.push(b'a');
        assert_eq!(decode(&report).unwrap().body, b"a");
        for n in 0..report.len() {
            assert!(decode(&report[..n]).is_err());
        }
        for (index, value) in [
            (0, 1_u32),
            (1, 65537),
            (3, 0),
            (4, 2),
            (5, 0),
            (6, 0),
            (7, u32::MAX),
            (8, 1284257),
            (9, 0),
            (9, 9),
            (9, 1 << 20),
        ] {
            let mut changed = report.clone();
            changed[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
            assert!(decode(&changed).is_err(), "field {index}");
        }
        report.push(0);
        assert!(decode(&report).is_err());
    }

    #[test]
    fn image_requires_a_full_guard_page_and_no_writable_code() {
        let segment = |flags, virtual_address, memory_size| elf64_program_header {
            kind: 1,
            flags,
            offset: page,
            virtual_address,
            physical_address: virtual_address,
            file_size: 0,
            memory_size,
            alignment: page,
        };
        let mut elf = parsed_elf64 {
            kind: 2,
            machine: 62,
            entry: 0x400000,
            program_headers: vec![
                elf64_program_header {
                    file_size: page,
                    ..segment(5, 0x400000, page)
                },
                segment(6, arena_base, arena_bytes),
                segment(6, arena_base + arena_bytes + page, stack_bytes),
                elf64_program_header {
                    kind: 0x6474_e551,
                    ..segment(6, 0, 0)
                },
            ],
            section_headers: vec![],
        };
        assert_eq!(inspect(&elf), Ok(page));
        elf.program_headers[2].virtual_address -= page;
        assert!(inspect(&elf).is_err());
        elf.program_headers[2].virtual_address += page;
        elf.program_headers[0].flags = 7;
        assert!(inspect(&elf).is_err());
    }
}
