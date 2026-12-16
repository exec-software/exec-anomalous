//! The freestanding artifact reads only a package, limits, ceiling and optional
//! snapshot. Compare its complete output and accounting in the host process.
use super::*;
use anomalous_program_flow::{
    authority,
    preference_response::{desktop, sidebar},
};

const binary: &str = "desktop-preferences-probe";
const page: u64 = 4096;
const arena_base: u64 = 0xa04000;
const arena_bytes: u64 = 320 * page;
const stack_bytes: u64 = 256 * page;
const header_bytes: usize = 40;

pub(crate) struct probe {
    path: PathBuf,
    kind: preference_kind,
}

impl probe {
    pub(crate) fn build(kind: preference_kind) -> Result<Self, String> {
        let feature = match kind {
            preference_kind::desktop => "probe",
            preference_kind::sidebar => "sidebar-probe",
            _ => return Err("no standalone probe for this preference".into()),
        };
        if !cfg!(all(target_arch = "x86_64", target_os = "linux")) {
            return Err("the freestanding probe transport needs an x86-64 Linux host".into());
        }
        let root = repository_root()?;
        elf_application_artifact::build_vessel(&root, binary, Some(feature), None)?;
        let path = root.join("target/x86_64-unknown-none/release").join(binary);
        let bytes = fs::read(&path).map_err(|e| format!("read preference probe: {e}"))?;
        let rx = inspect(&parse_elf64(&bytes)?)?;
        println!(
            "freestanding {kind:?} probe uses {rx} RX bytes ({} pages)",
            rx.div_ceil(page)
        );
        Ok(Self { path, kind })
    }
}

fn inspect(elf: &parsed_elf64) -> Result<u64, String> {
    let [image, arena, stack, host_stack] = elf.program_headers.as_slice() else {
        return Err("unexpected preference probe segment count".into());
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
        "preference probe lost its isolated image, guarded arena or stack",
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

fn decode(kind: preference_kind, bytes: &[u8]) -> Result<receipt, String> {
    let (header, body) = bytes
        .split_at_checked(header_bytes)
        .ok_or("short preference probe report")?;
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
    let maximum_image = match kind {
        preference_kind::desktop => desktop::maximum_image_bytes,
        preference_kind::sidebar => sidebar::maximum_image_bytes,
        _ => return Err("unexpected preference probe kind".into()),
    };
    let reserved = (maximum_image as u64) + 2 * page + u64::from(validation) + u64::from(execution);
    ensure(
        used as u64 == reserved
            && reserved <= arena_bytes
            && reads <= 1
            && instructions <= flow::maximum_steps as u32
            && validation > 0
            && execution > 0
            && touched > 0
            && u64::from(touched) < stack_bytes
            && touched.is_multiple_of(8)
            && body.len() == length as usize
            && body.len() <= flow::maximum_preference_output_bytes
            && match status {
                0 => instructions != 0 && reads == 1 && writes == 1 && length != 0,
                1 | 3 => instructions != 0 && reads == 1 && writes == 0 && length == 0,
                // Fuel may expire after the complete body has been staged.
                2 => reads <= instructions && writes <= reads && length == 0,
                4..=6 => [instructions, line, reads, writes, length] == [0; 5],
                42..=44 if kind == preference_kind::sidebar => {
                    instructions != 0 && reads == 1 && writes == 0 && length == 0
                }
                _ => false,
            },
        "preference probe reported invalid resources or partial output",
    )?;
    Ok(receipt {
        effects: [status, instructions, line, reads, writes, length],
        body: body.to_vec(),
        stack_touched: touched,
        workspaces: [validation, execution, used],
    })
}

fn packet(image: &[u8], length: u32, state: &[u8], budget: limits, ceiling: u64) -> Vec<u8> {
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
    request
}

impl probe {
    fn run(
        &self,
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
        let request = packet(image, length, state, budget, ceiling);
        let output = self.exchange(request, false)?;
        decode(self.kind, &output)
    }

    fn exchange(&self, request: Vec<u8>, malformed: bool) -> Result<Vec<u8>, String> {
        let mut child = Command::new(&self.path)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("start freestanding preference probe: {e}"))?;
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
                        Err(e) => format!("wait for preference probe: {e}"),
                        _ => "preference probe timed out".into(),
                    });
                }
            }
        };
        let sent = writer
            .join()
            .map_err(|_| "preference probe writer panicked")?;
        let status = status?;
        let mut output = Vec::new();
        child
            .stdout
            .take()
            .unwrap()
            .take((header_bytes + flow::maximum_preference_output_bytes + 1) as u64)
            .read_to_end(&mut output)
            .map_err(|e| format!("read preference probe: {e}"))?;
        if malformed {
            ensure(
                status.code() == Some(2) && output.is_empty(),
                format!("expected transport rejection without output, got {status}"),
            )?;
        } else {
            ensure(
                status.success(),
                format!("preference probe failed with {status}"),
            )?;
        }
        // An invalid length can close the reader before the last bytes enter
        // the pipe. Only the explicit framing error above permits that close.
        if let Err(error) = sent
            && !(malformed && error.kind() == std::io::ErrorKind::BrokenPipe)
        {
            return Err(format!("write preference probe request: {error}"));
        }
        Ok(output)
    }

    fn required(&self) -> u64 {
        authority::console_write | self.kind.required_service()
    }

    fn check_refusal(&self, image: &[u8], ceiling: u64, status: u32) -> Result<(), String> {
        let budget = limits {
            output_bytes: flow::maximum_preference_output_bytes,
            ..limits::default()
        };
        let report = self.run(image, Ok(None), budget, ceiling)?;
        ensure(
            report.effects == [status, 0, 0, 0, 0, 0],
            format!(
                "freestanding admission expected status {status} for ceiling {ceiling:#x}, got {:?}",
                report.effects
            ),
        )
    }

    pub(crate) fn denied(&self, image: &[u8], ceiling: u64) -> Result<(), String> {
        self.check_refusal(image, ceiling, 5)
    }

    pub(crate) fn invalid_image(&self, image: &[u8]) -> Result<(), String> {
        self.check_refusal(image, self.required(), 6)
    }

    pub(crate) fn compare(
        &self,
        image: &[u8],
        test: &case<'_>,
        reference: anomalous_program_executor::execution,
    ) -> Result<(), String> {
        // The standalone input page rejects an oversized length before the
        // provider runs. Supply the whole frame so EOF cannot explain rejection.
        if let Ok(Some(bytes)) = test.contents
            && bytes.len() > flow::maximum_preference_state_bytes
        {
            ensure(
                reference.outcome == Err(execution_error::service),
                "unexpected oversized host outcome",
            )?;
            let request = packet(
                image,
                bytes.len() as u32,
                bytes,
                test.budget,
                self.required(),
            );
            self.exchange(request, true)?;
            println!(
                "freestanding {:?} rejected the oversized snapshot at input",
                self.kind
            );
            return Ok(());
        }
        let report = self.run(image, test.contents, test.budget, self.required())?;
        let status = match reference.outcome {
            Ok(0) => 0,
            Ok(code @ 42..=44) if self.kind == preference_kind::sidebar => code as u32,
            Err(execution_error::output_limit) => 1,
            Err(execution_error::instruction_limit) => 2,
            Err(execution_error::service) => 3,
            Err(execution_error::invalid_limits) => 4,
            _ => return Err("unexpected preference reference outcome".into()),
        };
        let expected = [
            status,
            reference.statistics.instructions as u32,
            reference.line as u32,
            test.reads as u32,
            reference.statistics.console_calls as u32,
            test.expected.bytes().len() as u32,
        ];
        ensure(
            report.effects == expected && report.body == test.expected.bytes(),
            format!(
                "freestanding {:?} {} disagreed with host or Linux, expected {:?}, received {:?}",
                self.kind, test.name, expected, report.effects
            ),
        )?;
        if test.name == "absent" {
            let [validation, execution, used] = report.workspaces;
            println!(
                "freestanding validation={validation}, execution={execution}, arena={used}/{arena_bytes} bytes"
            );
        }
        println!(
            "freestanding {:?} {} matched, stack touched {} bytes",
            self.kind, test.name, report.stack_touched
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_reject_partial_output_and_inconsistent_resource_counts() {
        let decode = |bytes: &[u8]| decode(preference_kind::desktop, bytes);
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
    fn sidebar_reports_distinguish_application_rejection_from_late_exhaustion() {
        let report = |effects: [u32; 6], used: u32| {
            effects
                .into_iter()
                .chain([748048, 330736, used, 865008])
                .flat_map(u32::to_le_bytes)
                .collect::<Vec<_>>()
        };
        let sidebar_report = |fields| report(fields, 1202336);
        for code in 42..=44 {
            let effects = [code, 251, 14, 1, 0, 0];
            let bytes = sidebar_report(effects);
            assert_eq!(
                decode(preference_kind::sidebar, &bytes).unwrap().effects,
                effects
            );
            assert!(decode(preference_kind::desktop, &report(effects, 1284256)).is_err());
        }
        let late = [2, 21536, 12, 1, 1, 0];
        assert_eq!(
            decode(preference_kind::sidebar, &sidebar_report(late))
                .unwrap()
                .effects,
            late
        );
        for effects in [
            [42, 251, 14, 0, 0, 0],
            [44, 251, 14, 1, 1, 0],
            [45, 251, 14, 1, 0, 0],
            [2, 21536, 12, 0, 1, 0],
            [5, 0, 0, 1, 0, 0],
        ] {
            assert!(decode(preference_kind::sidebar, &sidebar_report(effects)).is_err());
        }
        let mut leaked = sidebar_report([2, 21536, 12, 1, 1, 1]);
        leaked.push(b'a');
        assert!(decode(preference_kind::sidebar, &leaked).is_err());
        assert!(decode(preference_kind::sidebar, &report(late, 1284256)).is_err());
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
