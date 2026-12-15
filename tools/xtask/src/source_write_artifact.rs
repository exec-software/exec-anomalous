//! Deterministic controlled userspace fixture; no Linux artifact is modified.
use super::*;

pub(super) const source_grant: u64 = anomalous_veil_protocol::source_read::source_grant;
pub(super) const source_length: u64 = 5 * 4096;
pub(super) const rw_base: u64 = mapping_base + 2 * 4096;
pub(super) const rw_length: u64 = 2 * 4096;
pub(super) const mapping_base: u64 = 0x1_0000_0000;
pub(super) const rx_base: u64 = mapping_base + 4096;
pub(super) const nonce_base: u64 = 0x7265_785f_6e6f_6e63;
pub(super) const post_return_mask: u64 = 0x55aa_55aa_55aa_55aa;
pub(super) const timer_wait_passes: u64 = 65536;
pub(super) const zero_source_length: u64 = 6 * 4096;
pub(super) const zero_byte_length: u64 = 0xcd90;
pub(super) const zero_rounded_length: u64 = 13 * 4096;
pub(super) const zero_base: u64 = rw_base + rw_length;
pub(super) const zero_first_byte: u8 = 0x3c;
pub(super) const zero_last_byte: u8 = 0xc3;
const zero_reservation_length: u64 = zero_base - mapping_base + zero_byte_length;
const counter_seed: u64 = 0x6666_7777_8888_9999;
const prefix: &str = "x86_64_source_mapping_write";
const seeds: [(usize, u64); 7] = [
    (3, 0x1111_2222_3333_4444),
    (5, 0x2222_3333_4444_5555),
    (12, 0x3333_4444_5555_6666),
    (13, 0x4444_5555_6666_7777),
    (14, 0x5555_6666_7777_8888),
    (1, counter_seed),
    (11, 0x7777_8888_9999_aaaa),
];

pub(super) struct fixture {
    pub source: Vec<u8>,
    pub payload: Vec<u8>,
    pub data: Vec<u8>,
    pub facts: Vec<u8>,
    pub gate_offsets: [u64; 4],
    pub fault_offsets: [u64; 4],
    pub syscall_offsets: [u64; 3],
    pub timer_offsets: [u64; 3],
    pub zero_syscall_offset: Option<u64>,
}

#[derive(Default)]
struct code {
    bytes: Vec<u8>,
    failed_branches: Vec<usize>,
}

impl code {
    fn emit(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }
    fn mov(&mut self, register: usize, value: u64) {
        assert!(register < 16);
        self.emit(&[0x48 | u8::from(register >= 8), 0xb8 + register as u8 % 8]);
        self.emit(&value.to_le_bytes());
    }
    fn pad(&mut self, offset: usize) {
        assert!(self.bytes.len() <= offset);
        self.bytes.resize(offset, 0);
    }
    fn branch(&mut self, opcode: &[u8]) -> usize {
        self.emit(opcode);
        let offset = self.bytes.len();
        self.emit(&[0; 4]);
        offset
    }
    fn resolve(&mut self, offset: usize, target: usize) {
        let relative = i32::try_from(target as i64 - (offset + 4) as i64).unwrap();
        self.bytes[offset..offset + 4].copy_from_slice(&relative.to_le_bytes());
    }
    fn fail_unless_equal(&mut self) {
        let offset = self.branch(&[0x0f, 0x85]);
        self.failed_branches.push(offset);
    }
    fn finish_failures(&mut self) {
        let target = self.bytes.len();
        self.emit(&[0x0f, 0x0b]);
        for offset in core::mem::take(&mut self.failed_branches) {
            self.resolve(offset, target);
        }
    }
    fn arguments(&mut self, operation: u64, args: [u64; 6]) {
        self.mov(0, operation);
        for (register, value) in [7, 6, 2, 10, 8, 9].into_iter().zip(args) {
            self.mov(register, value);
        }
    }
    fn native(&mut self, operation: u64, args: [u64; 6]) {
        self.arguments(operation, args);
        self.emit(&[0xcd, 0xf4, 0x48, 0x85, 0xc0]); // INT; TEST RAX,RAX.
        self.fail_unless_equal();
    }
}

fn syscall_args(sequence: u64, reservation: u64) -> [u64; 6] {
    match sequence {
        1 => [mapping_base, reservation, 1, 0, source_grant, 0],
        2 => [rx_base, 4096, 5, 0, source_grant, 4096],
        3 => [rw_base, rw_length, 3, 0, source_grant, 8192],
        4 => [zero_base, zero_byte_length, 3, 0, 0, 0],
        _ => panic!("unrecognized controlled syscall"),
    }
}

fn syscall(source: &mut code, sequence: u64, reservation: u64) -> u64 {
    for (register, value) in seeds {
        source.mov(register, value);
    }
    source.arguments(9, syscall_args(sequence, reservation));
    source.emit(&[0x4d, 0x39, 0xff, 0x0f, 0x05]);
    let site = source.bytes.len() as u64;
    source.mov(
        13,
        match sequence {
            1 => mapping_base,
            2 => rx_base,
            3 => rw_base,
            _ => zero_base,
        },
    );
    source.emit(&[0x4c, 0x39, 0xe8]);
    source.fail_unless_equal();
    site
}

fn request_words(native: &mut code, sequence: u64, source_bytes: u64, digest: u64) {
    native.native(24, [0; 6]);
    native.emit(&[0x49, 0x89, 0xcc]); // MOV R12,RCX (incarnation).
    native.mov(3, 0x800100);
    let (base, length, offset, rights) = if sequence == 2 {
        (rx_base, 4096, 4096, 5)
    } else {
        (rw_base, rw_length, 8192, 3)
    };
    for (index, value) in [
        sequence,
        1,
        0,
        source_grant,
        source_bytes,
        digest,
        base,
        length,
        offset,
        rights,
        0,
        0,
    ]
    .into_iter()
    .enumerate()
    {
        if index == 2 {
            native.emit(&[0x4c, 0x89, 0xe0]);
        } else {
            native.mov(0, value);
        }
        native.emit(&[0x48, 0x89, 0x43, (index * 8) as u8]);
    }
}

fn refused(native: &mut code, operation: u64, args: [u64; 6]) {
    native.arguments(operation, args);
    native.emit(&[0xcd, 0xf4, 0x48, 0x83, 0xf8, 4]); // CMP RAX,invalid.
    native.fail_unless_equal();
}

fn zero_witness(source: &mut code, reservation: u64) -> u64 {
    let offset = syscall(source, 4, reservation);
    source.mov(0, 0);
    source.mov(1, zero_rounded_length / 8);
    source.mov(7, zero_base);
    source.emit(&[0xfc, 0xf3, 0x48, 0xaf]); // CLD; REPE SCASQ.
    source.fail_unless_equal();
    source.emit(&[0x48, 0x85, 0xc9]); // TEST RCX,RCX.
    source.fail_unless_equal();
    for (address, value) in [
        (zero_base, zero_first_byte),
        (zero_base + zero_rounded_length - 1, zero_last_byte),
    ] {
        source.mov(0, address);
        source.emit(&[0xc6, 0, value, 0x80, 0x38, value]);
        source.fail_unless_equal();
    }
    for (address, value) in [(rw_base, 0xa5), (rw_base + rw_length - 1, 0x5a)] {
        source.mov(0, address);
        source.emit(&[0x80, 0x38, value]);
        source.fail_unless_equal();
    }
    offset
}

pub(super) fn fixture() -> fixture {
    fixture_variant(false)
}

pub(super) fn zero_fixture() -> fixture {
    fixture_variant(true)
}

fn fixture_variant(zero_backed: bool) -> fixture {
    let (source_bytes, reservation) = if zero_backed {
        (zero_source_length, zero_reservation_length)
    } else {
        (source_length, source_length)
    };
    let mut source = code::default();
    let entry = source.branch(&[0xe9]);
    source.pad(0x80);
    source.emit(&[0x0f, 0x0b]);
    source.pad(0x100);
    source.resolve(entry, 0x100);
    let mut syscalls = [0; 3];
    syscalls[0] = syscall(&mut source, 1, reservation);
    syscalls[1] = syscall(&mut source, 2, reservation);
    source.mov(0, mapping_base + 0x1100);
    source.emit(&[0xff, 0xe0]);
    source.finish_failures();
    source.pad(0x1100);
    // The third syscall and its saved continuation are physically fetched from
    // the retained RX page before the disjoint write replacement is requested.
    syscalls[2] = syscall(&mut source, 3, reservation);
    for (address, value) in [(rw_base, 0xa5), (rw_base + rw_length - 1, 0x5a)] {
        source.mov(0, address);
        source.emit(&[0xc6, 0x00, value, 0x80, 0x38, value]);
        source.fail_unless_equal(); // Real CPL3 store then load/compare.
    }
    // Poll a controlled telemetry gate until a real timer entry/return occurred
    // at one of these exact PAUSE instructions. The gate changes only RAX.
    for (register, value) in seeds {
        source.mov(register, value);
    }
    source.arguments(33, [0; 6]);
    let poll = source.bytes.len();
    source.mov(0, 33);
    source.emit(&[0x4d, 0x39, 0xff, 0xcd, 0xf4]);
    let query_return = source.bytes.len() as u64;
    source.emit(&[0x48, 0x85, 0xc0]);
    let timer_seen = source.branch(&[0x0f, 0x85]);
    // Give the timer a bounded userspace interval between expensive gate
    // validations. LOOP changes only RCX, preserving the PAUSE frame's flags.
    source.mov(1, timer_wait_passes);
    let wait_start = source.bytes.len() as u64;
    for _ in 0..32 {
        source.emit(&[0xf3, 0x90]);
    }
    let wait_end = source.bytes.len() as u64;
    source.emit(&[0xe2, 0xbe]); // LOOP back over exactly 32 PAUSE instructions.
    source.mov(1, counter_seed);
    let retry = source.branch(&[0xe9]);
    source.resolve(retry, poll);
    let done = source.bytes.len();
    source.resolve(timer_seen, done);
    let timers = [wait_start, wait_end, query_return];
    let zero_syscall_offset = zero_backed.then(|| zero_witness(&mut source, reservation));
    source.mov(0, mapping_base + 0x1500);
    source.emit(&[
        0x4c, 0x89, 0xfa, 0x48, 0x69, 0xd2, 0x80, 0x01, 0, 0, 0x48, 0x01, 0xd0, 0xff, 0xe0,
    ]); // RAX += scenario * 0x180; JMP RAX.
    source.finish_failures();
    let mut gates = [0; 4];
    let mut faults = [0; 4];
    for scenario in 0..4 {
        source.pad(0x1500 + scenario * 0x180);
        for (register, value) in seeds {
            source.mov(register, value);
        }
        source.arguments(31, [nonce_base ^ scenario as u64, 0, 0, 0, 0, 0]);
        source.emit(&[0x4d, 0x39, 0xff, 0xcd, 0xf4]);
        gates[scenario] = source.bytes.len() as u64;
        source.emit(&[0x48, 0x39, 0xf8]);
        source.fail_unless_equal();
        source.mov(14, (nonce_base ^ scenario as u64) ^ post_return_mask);
        source.emit(&[0x4d, 0x39, 0xff]);
        match scenario {
            0 => {
                faults[scenario] = source.bytes.len() as u64;
                source.emit(&[0x0f, 0x0b]);
            }
            1 | 3 => {
                source.mov(
                    0,
                    mapping_base + if scenario == 1 { 0x1f80 } else { 0x4080 },
                );
                faults[scenario] = source.bytes.len() as u64;
                source.emit(&[0xc6, 0x00, 0xc3]);
            }
            _ => {
                faults[scenario] = if zero_backed {
                    zero_base - mapping_base
                } else {
                    0x2080
                };
                source.mov(0, mapping_base + faults[scenario]);
                source.emit(&[0xff, 0xe0]);
            }
        }
        source.finish_failures();
    }
    source.pad(0x1f80);
    source.emit(&[0x5a]);
    source.pad(0x2000);
    source.emit(&[0x11]);
    source.pad(0x2080);
    source.emit(&[0x0f, 0x0b]);
    source.pad(0x3fff);
    source.emit(&[0x22]);
    source.pad(0x4080);
    source.emit(&[0x33]);
    if zero_backed {
        source.pad(0x5000);
        source.emit(&[0x44]);
        source.pad(0x5fff);
        source.emit(&[0x55]);
    }
    source.pad(source_bytes as usize);
    let digest = linux_loader_entry_artifact::fnv64(&source.bytes);
    let mut facts = b"ANFSB001".to_vec();
    for word in [source_grant, source_bytes, digest]
        .into_iter()
        .chain(gates)
        .chain(faults)
        .chain(syscalls)
        .chain(timers)
        .chain(zero_syscall_offset)
    {
        facts.extend(word.to_le_bytes());
    }
    let mut native = code::default();
    native.native(0, [0; 6]);
    native.emit(&[0x48, 0x83, 0xfa, 1]);
    let peer_branch = native.branch(&[0x0f, 0x84]);
    native.native(24, [0; 6]);
    native.emit(&[0x49, 0x89, 0xcc]);
    native.native(
        26,
        [1, source_grant, mapping_base, reservation, source_bytes, 1],
    );
    for operation in [27, 28] {
        native.arguments(operation, [1, 1, 0, 0, 0, 0]);
        native.emit(&[0x4c, 0x89, 0xe2, 0xcd, 0xf4, 0x48, 0x85, 0xc0]);
        native.fail_unless_equal();
    }
    native.native(20, [1, mapping_base, 0, 0, 0, 0]);
    request_words(&mut native, 2, source_bytes, digest);
    native.native(30, [2, 0x800100, 96, 0, 0, 0]);
    native.native(20, [2, rx_base, 0, 0, 0, 0]);
    request_words(&mut native, 3, source_bytes, digest);
    for (operation, args) in [
        (32, [2, 0x800100, 96, 0, 0, 0]),
        (32, [3, 0x800100, 95, 0, 0, 0]),
        (32, [3, 0x800100, 96, 1, 0, 0]),
        (30, [3, 0x800100, 96, 0, 0, 0]),
    ] {
        refused(&mut native, operation, args);
    }
    native.mov(0, 1);
    native.emit(&[0x48, 0x89, 0x43, 80]);
    refused(&mut native, 32, [3, 0x800100, 96, 0, 0, 0]);
    native.mov(0, 0);
    native.emit(&[0x48, 0x89, 0x43, 80]);
    native.native(32, [3, 0x800100, 96, 0, 0, 0]);
    refused(&mut native, 32, [3, 0x800100, 96, 0, 0, 0]);
    native.native(20, [3, rw_base, 0, 0, 0, 0]);
    if zero_backed {
        native.native(20, [4, zero_base, 0, 0, 0, 0]);
    }
    native.emit(&[0x0f, 0x0b]);
    let peer = native.bytes.len();
    native.resolve(peer_branch, peer);
    native.native(5, [0; 6]);
    native.finish_failures();
    fixture {
        source: source.bytes,
        payload: native.bytes,
        data: vec![0; 512],
        facts,
        gate_offsets: gates,
        fault_offsets: faults,
        syscall_offsets: syscalls,
        timer_offsets: timers,
        zero_syscall_offset,
    }
}

pub(super) fn expected_destination(fixture: &fixture) -> Vec<u8> {
    let mut bytes = fixture.source.clone();
    bytes[0x2000] = 0xa5;
    bytes[0x3fff] = 0x5a;
    bytes
}

fn seeded_frame(scenario: u64) -> [u64; 22] {
    let mut frame = [0; 22];
    // Encoding register numbers differ from the architecture's saved-word order.
    for ((_, value), slot) in seeds.into_iter().zip([1, 4, 11, 12, 13, 2, 10]) {
        frame[slot] = value;
    }
    frame[14] = scenario;
    frame[18] = 0x33;
    frame[19] = 0x246;
    frame[20] = 0x7fff_0001_0000;
    frame[21] = 0x2b;
    frame
}

pub(super) fn expected_reply_frame(scenario: u64, sequence: u64, facts: &fixture) -> [u64; 22] {
    let mut frame = seeded_frame(scenario);
    frame[0] = 9;
    let reservation = if facts.zero_syscall_offset.is_some() {
        zero_reservation_length
    } else {
        source_length
    };
    for (slot, word) in [6, 5, 3, 9, 7, 8]
        .into_iter()
        .zip(syscall_args(sequence, reservation))
    {
        frame[slot] = word;
    }
    frame[17] = match sequence {
        1 | 2 => 0x400000 + facts.syscall_offsets[sequence as usize - 1],
        3 => mapping_base + facts.syscall_offsets[2],
        _ => mapping_base + facts.zero_syscall_offset.unwrap(),
    };
    frame[2] = frame[17];
    frame[10] = frame[19];
    frame[15] = 0x100;
    frame
}

pub(super) fn expected_gate_frame(scenario: u64, facts: &fixture) -> [u64; 22] {
    let mut frame = seeded_frame(scenario);
    frame[0] = 31;
    frame[6] = nonce_base ^ scenario;
    frame[15] = 0xf4;
    frame[17] = mapping_base + facts.gate_offsets[scenario as usize];
    frame
}

pub(super) fn expected_timer_frame(
    scenario: u64,
    instruction_pointer: u64,
    remaining_passes: u64,
) -> [u64; 22] {
    let mut frame = seeded_frame(scenario);
    frame[0] = 0;
    frame[2] = remaining_passes;
    frame[15] = 32;
    frame[17] = instruction_pointer;
    frame
}

pub(super) fn expected_fault_frame(scenario: u64, facts: &fixture) -> [u64; 22] {
    let mut frame = expected_gate_frame(scenario, facts);
    frame[0] = match scenario {
        0 => nonce_base,
        1 => mapping_base + 0x1f80,
        2 => mapping_base + facts.fault_offsets[2],
        _ => mapping_base + 0x4080,
    };
    frame[13] = (nonce_base ^ scenario) ^ post_return_mask;
    frame[15] = if scenario == 0 { 6 } else { 14 };
    frame[16] = match scenario {
        0 => 0,
        1 | 3 => 7,
        _ => 21,
    };
    frame[17] = mapping_base + facts.fault_offsets[scenario as usize];
    frame[19] |= 1 << 16;
    frame
}

pub(super) struct artifact {
    pub object: PathBuf,
    fixture: fixture,
}

pub(super) fn retained(root: &Path) -> Result<fixture, String> {
    retained_variant(root, "source-mapping-write", fixture())
}

pub(super) fn retained_zero(root: &Path) -> Result<fixture, String> {
    retained_variant(root, "source-mapping-zero", zero_fixture())
}

fn retained_variant(root: &Path, directory: &str, fixture: fixture) -> Result<fixture, String> {
    for (name, expected) in [
        ("source", &fixture.source),
        ("payload", &fixture.payload),
        ("data", &fixture.data),
        ("facts", &fixture.facts),
    ] {
        let path = root.join(format!("build/{directory}/{name}.bin"));
        if fs::metadata(&path).map_err(|e| e.to_string())?.len() != expected.len() as u64
            || fs::read(path).map_err(|e| e.to_string())? != *expected
        {
            return Err(format!(
                "controlled {name} differs from independent fixture construction"
            ));
        }
    }
    Ok(fixture)
}

pub(super) fn package_image(root: &Path, build: &Path) -> Result<artifact, String> {
    package_variant(root, build, "source-mapping-write", "write", fixture())
}

pub(super) fn package_zero_image(root: &Path, build: &Path) -> Result<artifact, String> {
    package_variant(root, build, "source-mapping-zero", "zero", zero_fixture())
}

fn package_variant(
    root: &Path,
    build: &Path,
    directory: &str,
    scope: &str,
    fixture: fixture,
) -> Result<artifact, String> {
    let output = build.join(directory);
    fs::create_dir_all(&output).map_err(|e| e.to_string())?;
    let output = fs::canonicalize(output).map_err(|e| e.to_string())?;
    let mut assembly = String::from(".section .rodata.source_mapping_write,\"a\",@progbits\n");
    for (name, bytes) in [
        ("source", &fixture.source),
        ("payload", &fixture.payload),
        ("data", &fixture.data),
        ("facts", &fixture.facts),
    ] {
        fs::write(output.join(format!("{name}.bin")), bytes).map_err(|e| e.to_string())?;
        if name != "source" {
            assembly.push_str(&format!(".balign 16\n.global {prefix}_{name}_start\n.global {prefix}_{name}_end\n{prefix}_{name}_start:\n.incbin \"{name}.bin\"\n{prefix}_{name}_end:\n"));
        }
    }
    assembly.push_str(".section .note.GNU-stack,\"\",@progbits\n");
    fs::write(output.join("embedding.S"), assembly).map_err(|e| e.to_string())?;
    let object = output.join("payload.o");
    run_checked(
        &output,
        "as",
        [
            "--64".into(),
            "-o".into(),
            object.clone().into_os_string(),
            "embedding.S".into(),
        ],
    )?;
    for name in ["source", "payload"] {
        let listing = Command::new("objdump")
            .current_dir(&output)
            .args([
                "-D",
                "-b",
                "binary",
                "-m",
                "i386:x86-64",
                "-M",
                "intel",
                &format!("{name}.bin"),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !listing.status.success() {
            return Err("controlled disassembly failed".into());
        }
        fs::write(output.join(format!("{name}.disassembly")), listing.stdout)
            .map_err(|e| e.to_string())?;
    }
    let source_bytes = fixture.source.len();
    fs::write(output.join("report.json"), format!("{{\"scope\":\"controlled-source-{scope}-input\",\"executed\":false,\"source_bytes\":{source_bytes},\"source_sha256\":\"{}\",\"payload_sha256\":\"{}\"}}\n",
        native_durable_smoke::sha256(&output.join("source.bin"))?, native_durable_smoke::sha256(&output.join("payload.bin"))?))
        .map_err(|e| e.to_string())?;
    let fixture = retained_variant(root, directory, fixture)?;
    Ok(artifact { object, fixture })
}

pub(super) fn inspect_image(root: &Path, path: &Path, artifact: &artifact) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let elf = parse_elf64(&bytes)?;
    let symbols = native_application_artifact::listing(root, path)?;
    let rodata = (
        symbol_u64_from_listing(&symbols, "kernel_rodata_start")?,
        symbol_u64_from_listing(&symbols, "kernel_rodata_end")?,
    );
    let mut ranges = Vec::new();
    for (name, expected) in [
        ("facts", &artifact.fixture.facts),
        ("payload", &artifact.fixture.payload),
        ("data", &artifact.fixture.data),
    ] {
        let start = native_durable_artifact::exact_symbol(
            &symbols,
            &format!("{prefix}_{name}_start"),
            'R',
        )?;
        let end =
            native_durable_artifact::exact_symbol(&symbols, &format!("{prefix}_{name}_end"), 'R')?;
        if end.checked_sub(start) != Some(expected.len() as u64)
            || ranges.iter().any(|(a, b)| start < *b && *a < end)
        {
            return Err("controlled linked spans differ/overlap".into());
        }
        ranges.push((start, end));
        verify_linked_bytes(&bytes, &elf, (start, end), rodata, expected)?;
    }
    Ok(())
}

fn verify_linked_bytes(
    bytes: &[u8],
    elf: &parsed_elf64,
    span: (u64, u64),
    rodata: (u64, u64),
    expected: &[u8],
) -> Result<(), String> {
    let (start, end) = span;
    let sections = elf
        .section_headers
        .iter()
        .filter(|section| {
            section.flags & 2 != 0
                && section.address < end
                && section
                    .address
                    .checked_add(section.size)
                    .is_none_or(|limit| start < limit)
        })
        .collect::<Vec<_>>();
    let loads = elf
        .program_headers
        .iter()
        .filter(|load| {
            load.kind == 1
                && load.virtual_address < end
                && load
                    .virtual_address
                    .checked_add(load.memory_size)
                    .is_none_or(|limit| start < limit)
        })
        .collect::<Vec<_>>();
    // The kernel linker combines .text and .rodata in one PF_R|PF_X load.
    // Require the distinct allocated, non-writable, non-executable .rodata
    // section and linker interval; owned_execution maps that interval RO/NX.
    // Program-header permissions alone cannot establish that mapping policy.
    if expected.is_empty()
        || end.checked_sub(start) != Some(expected.len() as u64)
        || start < rodata.0
        || end > rodata.1
        || sections.len() != 1
        || sections[0].name != ".rodata"
        || sections[0].kind != 1
        || sections[0].flags != 2
        || start < sections[0].address
        || sections[0]
            .address
            .checked_add(sections[0].size)
            .is_none_or(|limit| end > limit)
        || loads.len() != 1
        || loads[0].flags != 5
        || loads[0]
            .virtual_address
            .checked_add(loads[0].memory_size)
            .is_none_or(|limit| end > limit)
        || elf_virtual_bytes(bytes, *loads[0], start, expected.len())? != expected
    {
        return Err("controlled linked bytes lack exact unique read-only rodata backing".into());
    }
    let section_offset = sections[0].offset.checked_add(start - sections[0].address);
    let load_offset = loads[0]
        .offset
        .checked_add(start - loads[0].virtual_address);
    if section_offset.is_none() || section_offset != load_offset {
        return Err("controlled linked section/load file backing differs".into());
    }
    Ok(())
}

pub(super) fn verify_absent(symbols: &str, bytes: &[u8]) -> Result<(), String> {
    if symbols.contains("source_mapping_write")
        || [
            &b"kernel.source_mapping_write_test"[..],
            &b"kernel.source_mapping_zero_test"[..],
            &b"opt/anomalous/source-mapping-zero"[..],
        ]
        .into_iter()
        .any(|marker| bytes.windows(marker.len()).any(|slice| slice == marker))
    {
        return Err("controlled source-write or zero profile leaked into normal image".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linked_fixture_requires_exact_rodata_permissions_extent_and_unique_backing() {
        let expected = [0x91; 16];
        let template = || parsed_elf64 {
            kind: 2,
            machine: 62,
            entry: 0x100000,
            program_headers: vec![elf64_program_header {
                kind: 1,
                flags: 5,
                offset: 0,
                virtual_address: 0x100000,
                physical_address: 0x100000,
                file_size: 32,
                memory_size: 32,
                alignment: 4096,
            }],
            section_headers: vec![elf64_section_header {
                name: ".rodata".into(),
                kind: 1,
                flags: 2,
                address: 0x100010,
                offset: 16,
                size: 16,
            }],
        };
        let mut bytes = [0; 32];
        bytes[16..].copy_from_slice(&expected);
        let verify = |elf: &parsed_elf64| {
            verify_linked_bytes(
                &bytes,
                elf,
                (0x100010, 0x100020),
                (0x100010, 0x100020),
                &expected,
            )
        };
        assert!(verify(&template()).is_ok());
        for change in 0..12 {
            let mut elf = template();
            match change {
                0 => elf.program_headers[0].flags = 7,
                1 => elf.section_headers[0].flags = 3,
                2 => elf.section_headers[0].flags = 6,
                3 => elf.section_headers[0].kind = 8,
                4 => elf.section_headers[0].size = 15,
                5 => elf.section_headers[0].offset = 0,
                6 => elf.program_headers[0].file_size = 31,
                7 => elf.program_headers.push(elf.program_headers[0]),
                8 => elf
                    .section_headers
                    .push(template().section_headers.remove(0)),
                9 => elf.section_headers[0].size = u64::MAX,
                10 => elf.program_headers[0].virtual_address = 0x100011,
                11 => elf.program_headers[0].memory_size = u64::MAX,
                _ => unreachable!(),
            }
            assert!(verify(&elf).is_err(), "mutation {change}");
        }
        bytes[16] ^= 1;
        assert!(
            verify_linked_bytes(
                &bytes,
                &template(),
                (0x100010, 0x100020),
                (0x100010, 0x100020),
                &expected
            )
            .is_err()
        );
        assert!(
            verify_linked_bytes(
                &[0x91; 32],
                &template(),
                (0x100010, 0x100020),
                (0x100010, 0x10001f),
                &expected
            )
            .is_err()
        );
    }

    #[test]
    fn fixture_sites_bind_exact_initialized_instructions_and_full_pages() {
        let f = fixture();
        assert_eq!(f.source.len(), 20480);
        assert_eq!(f.facts.len(), 144);
        // Exercise the actual shared decoder, not just our fixture encoder.
        // A separate fixture profile does not extend the protocol's grant set.
        let binding = anomalous_veil_protocol::source_read::source_binding::decode(
            &f.facts[..anomalous_veil_protocol::source_read::binding_size],
        )
        .unwrap();
        assert_eq!(binding.grant(), source_grant);
        assert_eq!(binding.length(), source_length);
        assert_eq!(
            binding.fnv64(),
            f.source.iter().copied().fold(
                anomalous_veil_protocol::source_read::fnv_offset,
                anomalous_veil_protocol::source_read::hash_byte,
            )
        );
        assert!(f.payload.len() < 32768);
        assert_eq!(f.source[0x1f80], 0x5a);
        for offset in f.syscall_offsets {
            assert_eq!(
                &f.source[offset as usize - 2..offset as usize],
                &[0x0f, 0x05]
            );
        }
        for offset in f.gate_offsets {
            assert_eq!(
                &f.source[offset as usize - 2..offset as usize],
                &[0xcd, 0xf4]
            );
        }
        for scenario in [0, 2] {
            let offset = f.fault_offsets[scenario] as usize;
            assert_eq!(&f.source[offset..offset + 2], &[0x0f, 0x0b]);
        }
        for scenario in [1, 3] {
            let offset = f.fault_offsets[scenario] as usize;
            assert_eq!(&f.source[offset..offset + 3], &[0xc6, 0, 0xc3]);
        }
        assert!(f.syscall_offsets[2] >= 0x1100 && f.syscall_offsets[2] < f.timer_offsets[0]);
        assert_eq!(f.timer_offsets[1] - f.timer_offsets[0], 64);
        for instruction in
            f.source[f.timer_offsets[0] as usize..f.timer_offsets[1] as usize].chunks_exact(2)
        {
            assert_eq!(instruction, [0xf3, 0x90]);
        }
        let start = f.timer_offsets[0] as usize;
        let end = f.timer_offsets[1] as usize;
        assert_eq!(&f.source[start - 10..start - 8], &[0x48, 0xb9]);
        assert_eq!(
            u64::from_le_bytes(f.source[start - 8..start].try_into().unwrap()),
            timer_wait_passes
        );
        assert_eq!(timer_wait_passes * 32, 2_097_152);
        // Decode the actual short branch: each positive RCX executes the full
        // PAUSE interval, and LOOP reaches zero without changing flags or RSP.
        assert_eq!(f.source[end], 0xe2);
        assert_eq!(
            end as isize + 2 + f.source[end + 1] as i8 as isize,
            start as isize
        );
        assert_eq!(&f.source[end + 2..end + 4], &[0x48, 0xb9]);
        assert_eq!(
            u64::from_le_bytes(f.source[end + 4..end + 12].try_into().unwrap()),
            counter_seed
        );
        assert_eq!(f.source[end + 12], 0xe9);
        let retry = i32::from_le_bytes(f.source[end + 13..end + 17].try_into().unwrap());
        let poll = (end as i64 + 17 + i64::from(retry)) as usize;
        assert_eq!(poll + 15, f.timer_offsets[2] as usize);
        assert_eq!(&f.source[poll..poll + 2], &[0x48, 0xb8]);
        assert_eq!(
            u64::from_le_bytes(f.source[poll + 2..poll + 10].try_into().unwrap()),
            33
        );
        assert_eq!(
            &f.source[poll + 10..poll + 15],
            &[0x4d, 0x39, 0xff, 0xcd, 0xf4]
        );
        assert_eq!(
            expected_destination(&f)
                .iter()
                .zip(&f.source)
                .filter(|(a, b)| a != b)
                .count(),
            2
        );
    }
}
