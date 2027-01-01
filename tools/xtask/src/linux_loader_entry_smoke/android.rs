//! Verify all twenty-one Android linker lifetimes with the existing Rust xtask
//! oracle so both profiles use identical boot, SYSCALL and saved-frame checks.
use super::*;
use anomalous_veil_protocol::invocation;

const ready: &str = "kernel.android_linker_test.ready";
const boundary: &str = "kernel.android_linker_test.boundary";
const held: &str = "kernel.android_linker_test.held";
const fs_reply: &str = "kernel.android_linker_test.fs_reply";
const identity_reply: &str = "kernel.android_linker_test.identity_reply";
const mapping_reply: &str = "kernel.android_linker_test.mapping_reply";
const tid_reply: &str = "kernel.android_linker_test.tid_reply";
const access_reply: &str = "kernel.android_linker_test.access_reply";
const entropy_reply: &str = "kernel.android_linker_test.entropy_reply";
const state_mapping_reply: &str = "kernel.android_linker_test.state_mapping_reply";
const vma_name_reply: &str = "kernel.android_linker_test.vma_name_reply";
const scheduler_reply: &str = "kernel.android_linker_test.scheduler_reply";
const stack_mapping_reply: &str = "kernel.android_linker_test.stack_mapping_reply";
const stack_guard_reply: &str = "kernel.android_linker_test.stack_guard_reply";
const altstack_reply: &str = "kernel.android_linker_test.altstack_reply";
const stack_name_reply: &str = "kernel.android_linker_test.stack_name_reply";
const relro_reply: &str = "kernel.android_linker_test.relro_reply";
const bss_name_reply: &str = "kernel.android_linker_test.bss_name_reply";
const globals_reply: &str = "kernel.android_linker_test.globals_reply";
const thread_reply: &str = "kernel.android_linker_test.thread_reply";
const allocator_mapping_reply: &str = "kernel.android_linker_test.allocator_mapping_reply";
const allocator_name_reply: &str = "kernel.android_linker_test.allocator_name_reply";
const passed: &str = "kernel.android_linker_test.passed";

// Properties of the pinned image and stack. Offset 0xd8 locates Bionic's
// temporary stack-backed thread control block.
const entry_rsp: u64 = stack_end - 0x100;
const tcb: u64 = entry_rsp - 0xd8;
const mapping_base: u64 = 0x1_0000_0000;
const state_base: u64 = 0x1_4000_0000;
const stack_mapping_base: u64 = 0x1_8000_0000;
const allocator_base: u64 = 0x1_c000_0000;
const allocator_name_address: u64 = 0x6000_9406;
const allocator_name: &[u8] = b"bionic_alloc_small_objects\0";
const altstack_base: u64 = stack_mapping_base + 0x4000;
const altstack_bytes: u64 = 0x8000;
const altstack_descriptor: u64 = entry_rsp - 0x15d0;
const altstack_name_address: u64 = 0x6000_89c6;
const altstack_name: &[u8] = b"thread signal stack\0";
const relro_base: u64 = 0x6018_0000;
const relro_bytes: u64 = 0xa000;
const data_base: u64 = 0x6018_c000;
const bss_base: u64 = data_base + memory_frame_size;
const bss_bytes: u64 = 0x1c000;
const bss_name_address: u64 = 0x6000_d478;
const bss_name: &[u8] = b".bss\0";
const state_name_address: u64 = 0x6000_1789;
const state_name: &[u8] = b"arc4random data\0";
const tid_address: u64 = 0x6019_d098;
// The libc globals object is strictly inside the named zero-fill suffix.
// The four-byte thread word lives in a later page of that same suffix.
const globals_base: u64 = bss_base + 0xb000;
const globals_bytes: u64 = 4 * memory_frame_size;
const _: () = assert!(
    bss_base < globals_base
        && globals_base + globals_bytes <= tid_address
        && tid_address + 4 <= bss_base + bss_bytes
);
const access_address: u64 = 0x6000_ab26;
const access_path: &[u8] = b"/dev/urandom\0";
const entropy_address: u64 = entry_rsp - 0x1640;
const startup_arguments: [u64; 6] = [0x1002, tcb, 0, 0, 0, 0];

const reply_witness: &[&str] = &[
    "request_hex",
    "frame_before_hex",
    "frame_after_hex",
    "correlation_hex",
    "next_correlation_hex",
];

fn fields(
    record: &structured_record,
    event: &str,
    numbers: &[(&str, u64)],
    flags: &[(&str, bool)],
    strings: &[&str],
) -> Result<(), String> {
    let names = numbers
        .iter()
        .map(|(key, _)| *key)
        .chain(flags.iter().map(|(key, _)| *key))
        .chain(strings.iter().copied())
        .collect::<Vec<_>>();
    require_control_header(record, event, &names)?;
    for &(name, value) in numbers {
        require_number(record, event, name, value)?;
    }
    for &(name, value) in flags {
        require_bool(record, event, name, value)?;
    }
    Ok(())
}

fn next_record<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
    event: &str,
) -> Result<structured_record, String> {
    let line = lines.next().ok_or_else(|| format!("missing {event}"))?;
    if line.len() > 4096 {
        return Err(format!("{event} exceeds 4096 bytes"));
    }
    let record = json_parser::new(line.trim()).parse_record()?;
    require_string(&record, event, "event", event)?;
    Ok(record)
}

// A launch can advance several calls. All long-lived receipts must refer
// to its actual terminal sequence, independent of the launch ordinal.
#[derive(Clone, Copy)]
struct lifetime {
    scenario: u64,
    returns: u64,
    native_calls: u64,
}

pub(super) fn verify_records(
    transcript: &str,
    plan: &[u64; plan_word_count],
    source: &[u8],
) -> Result<run_evidence, String> {
    let mut lines = transcript.lines().filter(|s| !s.trim().is_empty());
    let boot = events[..8]
        .iter()
        .map(|e| next_record(&mut lines, e))
        .collect::<Result<Vec<_>, _>>()?;
    validate_scheduler_boot_records(&boot)?;
    if source.len() as u64 != plan[2]
        || linux_loader_entry_artifact::fnv64(source) != plan[3]
        || plan[4..6] != [0x6004_4000, entry_rsp]
        || plan[12..16] != [0x4000_4600, 0x4000_0040, 0x6000_0000, 0x4000_d000]
    {
        return Err("Android source or launch geometry differs from the retained plan".into());
    }
    let mut vendor = None;
    for (scenario, returns, native_calls) in [
        (0, 0, 5),
        (1, 1, 11),
        (2, 3, 16),
        (3, 4, 22),
        (4, 5, 29),
        (5, 6, 32),
        (6, 7, 38),
        (7, 8, 46),
        (8, 9, 52),
        (9, 10, 55),
        (10, 11, 58),
        (11, 12, 64),
        (12, 13, 67),
        (13, 14, 71),
        (14, 15, 74),
        (15, 16, 77),
        (16, 17, 80),
        (17, 20, 89),
        (18, 22, 95),
        (19, 23, 101),
        (20, 24, 104),
    ] {
        let run = lifetime {
            scenario,
            returns,
            native_calls,
        };
        let cpu = verify_lifetime(&mut lines, run, plan, source)?;
        if vendor.as_ref().is_some_and(|prior| prior != &cpu) {
            return Err("Android CPU vendor changed across lifetimes".into());
        }
        vendor = Some(cpu);
    }
    if lines.next().is_some() {
        return Err("unexpected output after Android linker retirement".into());
    }
    Ok(run_evidence {
        stdout: None,
        total_frames: required_number(&boot[4], events[4], "total_frames")?,
        free_frames: required_number(&boot[4], events[4], "free_frames")?,
        unavailable_frames: required_number(&boot[4], events[4], "unavailable_frames")?,
    })
}

fn verify_lifetime<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
    run: lifetime,
    plan: &[u64; plan_word_count],
    source: &[u8],
) -> Result<String, String> {
    let mut next = |event: &str| next_record(lines, event);
    let scenario = run.scenario;
    let launch = next(ready)?;
    let cpu = verify_launch(&launch, scenario, plan)?;
    // All raw calls precede the reply records. The last call in each
    // lifetime retires unchanged, with no result or successor ticket.
    let calls = (0..=run.returns)
        .map(|_| next(boundary))
        .collect::<Result<Vec<_>, _>>()?;
    for (sequence, call) in (1..).zip(&calls) {
        let event = match sequence {
            seq if seq > run.returns => held,
            1 => fs_reply,
            2 | 3 | 6 => identity_reply,
            4 => mapping_reply,
            5 => tid_reply,
            7 => access_reply,
            8 => entropy_reply,
            9 => state_mapping_reply,
            10 => vma_name_reply,
            11 => scheduler_reply,
            12 => stack_mapping_reply,
            13 => stack_guard_reply,
            14 => altstack_reply,
            15 => stack_name_reply,
            16 => relro_reply,
            17 => bss_name_reply,
            18..=20 => globals_reply,
            21 | 22 => thread_reply,
            23 => allocator_mapping_reply,
            24 => allocator_name_reply,
            _ => return Err("unexpected Android linker reply".into()),
        };
        verify_call(call, &next(event)?, event, run, sequence, plan, source)?;
    }
    verify_retirement(&next(passed)?, run)?;
    Ok(cpu.to_owned())
}

fn verify_launch<'a>(
    launch: &'a structured_record,
    scenario: u64,
    plan: &[u64; plan_word_count],
) -> Result<&'a str, String> {
    fields(
        launch,
        ready,
        &[
            ("scenario", scenario),
            ("incarnation", scenario + 1),
            ("caller_task", 1),
            ("caller_generation", 1),
            ("veil_task", 3),
            ("veil_generation", 1),
            ("tasks", 3),
            ("regions", 9),
            ("user_pages", 438),
            ("source_bytes", plan[2]),
            ("source_fnv64", plan[3]),
            ("file_source_bytes", 0),
            ("file_source_fnv64", 0),
            ("file_source_pages", 0),
            ("initial_rip", plan[4]),
            ("initial_rsp", plan[5]),
            ("main_entry", plan[12]),
            ("main_phdr", plan[13]),
            ("interpreter_bias", plan[14]),
            ("break_start", plan[15]),
        ],
        &[],
        &["source_kind", "policy", "cpu"],
    )?;
    require_string(launch, ready, "source_kind", "privileged_fw_cfg")?;
    require_string(launch, ready, "policy", "userspace")?;
    let cpu = required_string(launch, ready, "cpu")?;
    if !["GenuineIntel", "AuthenticAMD", "HygonGenuine"].contains(&cpu) {
        return Err("unqualified Android linker CPU vendor".into());
    }
    Ok(cpu)
}

fn verify_call(
    call: &structured_record,
    evidence: &structured_record,
    event: &str,
    run: lifetime,
    sequence: u64,
    plan: &[u64; plan_word_count],
    source: &[u8],
) -> Result<(), String> {
    let scenario = run.scenario;
    // The getpid stub changes only EAX after arch_prctl. Bionic then calls
    // gettid through its variadic syscall wrapper, with different unused
    // arguments. The mmap stub passes -1 in R8D, zero-extending the raw word.
    let startup_saved = [
        entry_rsp - 0x60,
        entry_rsp - 0x410,
        0,
        0,
        tcb,
        entry_rsp + 0x20,
    ];
    let (number, syscall, r11, rsp, arguments, saved) = match sequence {
        1 => (
            158,
            0x600b_d455,
            0x246,
            entry_rsp - 0x438,
            startup_arguments,
            startup_saved,
        ),
        2 => (
            39,
            0x600b_c015,
            0x217,
            entry_rsp - 0x438,
            startup_arguments,
            startup_saved,
        ),
        3 => (
            186,
            0x600a_39c6,
            0x246,
            entry_rsp - 0x488,
            [10, 1, 0, 10, 0x001a_8101, 0],
            [0x6019_f488, entry_rsp - 0x450, 0, 0x6000_0900, 0, 0],
        ),
        4 => (
            9,
            0x600b_c678,
            0x246,
            entry_rsp - 0x15e8,
            [0, 0x3000, 3, 0x22, 0xffff_ffff, 0],
            [
                0x6019_f480,
                entry_rsp - 0x15d0,
                0x6001_b028,
                0x6000_0948,
                0x6019_f488,
                0x6000_0040,
            ],
        ),
        // __init_bionic_tls_ptrs leaves the mmap result in RSI. Bionic
        // then passes &main_thread.tid in RDI to set_tid_address.
        5 => (
            218,
            0x600b_d395,
            0x213,
            entry_rsp - 0x15c8,
            [tid_address, mapping_base, 3, 0x22, 0xffff_ffff, 0],
            [
                tcb,
                entry_rsp - 0x15a0,
                0x6001_b028,
                0x6000_0948,
                entry_rsp - 0x400,
                0x6000_0040,
            ],
        ),
        // A different guard calls gettid through the same syscall wrapper.
        // Its unused arguments and saved registers identify this call site.
        6 => (
            186,
            0x600a_39c6,
            0x246,
            entry_rsp - 0x1628,
            [8, 1, 0, 0xffff_ffff, 0, 0x6019_c8b8],
            [
                0x6019_c8b8,
                entry_rsp - 0x15f0,
                0x6001_b028,
                0x6000_0900,
                0,
                0x6019_d0a0,
            ],
        ),
        // access() tail-calls faccessat with the zero-extended AT_FDCWD.
        7 => (
            269,
            0x600b_c455,
            0x246,
            entry_rsp - 0x15e8,
            [0xffff_ff9c, access_address, 4, 0xffff_ffff, 1, 0x6019_c8b8],
            [
                0x6019_d080,
                entry_rsp - 0x15d0,
                0x6001_b028,
                0x6000_0948,
                8,
                0x6019_d0a0,
            ],
        ),
        // getentropy passes its caller's 40-byte stack buffer to getrandom.
        8 => (
            318,
            0x600b_d4d5,
            0x206,
            entry_rsp - 0x16c8,
            [entropy_address, 40, 1, 0xffff_ffff, 1, 0x6019_c8b8],
            [
                0x6019_d388,
                entry_rsp - 0x1660,
                40,
                40,
                entropy_address,
                entropy_address,
            ],
        ),
        // Bionic's random state allocation reaches the same mmap stub
        // as the TLS mapping with a different size and caller frame.
        9 => (
            9,
            0x600b_c678,
            0x246,
            entry_rsp - 0x1658,
            [0, 0x450, 3, 0x22, 0xffff_ffff, 0],
            [
                8,
                entry_rsp - 0x1600,
                0x6001_b028,
                0x6000_0948,
                0x6019_d080,
                0x6019_d0a0,
            ],
        ),
        // The prctl request names the returned mapping. Its register length
        // is still 1104 bytes even though the backing spans a full page.
        10 => (
            157,
            0x600b_be18,
            0x246,
            entry_rsp - 0x1658,
            [0x5356_4d41, 0, state_base, 0x450, state_name_address, 0],
            [
                8,
                entry_rsp - 0x1600,
                0x6001_b028,
                0x6000_0948,
                state_base,
                0x6019_d0a0,
            ],
        ),
        // After guard setup, publication omits the saved registers and
        // unused arguments. Their zeroes describe the public view only.
        11 => (145, 0x600b_cef5, 0x246, entry_rsp - 0x15f8, [0; 6], [0; 6]),
        // The 48 KiB request uses all six mmap arguments.
        12 => (
            9,
            0x600b_c678,
            0x246,
            entry_rsp - 0x15d8,
            [0, 0xc000, 3, 0x22, 0xffff_ffff, 0],
            [0; 6],
        ),
        // The next call asks to protect the first 16 KiB. Only its
        // address, length and protection arguments are published.
        13 => (
            10,
            0x600b_c095,
            0x246,
            entry_rsp - 0x15d8,
            [stack_mapping_base, 0x4000, 0, 0, 0, 0],
            [0; 6],
        ),
        // sigaltstack passes a pointer to the caller's stack above the
        // return address, with no destination for an old stack descriptor.
        14 => (
            131,
            0x600b_be75,
            0x246,
            entry_rsp - 0x15d8,
            [altstack_descriptor, 0, 0, 0, 0, 0],
            [0; 6],
        ),
        // The second prctl names just the registered stack, excluding
        // its guard. R9 is scratch and must not enter the public record.
        15 => (
            157,
            0x600b_be18,
            0x246,
            entry_rsp - 0x15d8,
            [
                0x5356_4d41,
                0,
                altstack_base,
                altstack_bytes,
                altstack_name_address,
                0,
            ],
            [0; 6],
        ),
        // The same mprotect stub now requests PROT_READ over the
        // interpreter's ten RELRO pages, leaving the next PT_LOAD writable.
        16 => (
            10,
            0x600b_c095,
            0x206,
            entry_rsp - 0x1648,
            [relro_base, relro_bytes, 1, 0, 0, 0],
            [0; 6],
        ),
        // The linker names the 28 zero-fill pages following the one
        // initialized data page. Do not publish the scratch value in R9.
        17 => (
            157,
            0x600b_be18,
            0x246,
            entry_rsp - 0x15f8,
            [0x5356_4d41, 0, bss_base, bss_bytes, bss_name_address, 0],
            [0; 6],
        ),
        // WriteProtected::initialize first makes the object read-only.
        // __libc_init_globals reopens it for initialization and seals it
        // again. All three calls use the same four pages and syscall stub.
        18..=20 => {
            let (flags, sp, protection) = match sequence {
                18 => (0x246, entry_rsp - 0x15d8, 1),
                19 => (0x202, entry_rsp - 0x15b8, 3),
                _ => (0x202, entry_rsp - 0x15b8, 1),
            };
            (
                10,
                0x600b_c095,
                flags,
                sp,
                [globals_base, globals_bytes, protection, 0, 0, 0],
                [0; 6],
            )
        }
        // gettid has no arguments, even when the syscall wrapper leaves
        // earlier values in the argument registers.
        21 => (186, 0x600a_39c6, 0x246, entry_rsp - 0x1668, [0; 6], [0; 6]),
        22 => (186, 0x600a_39c6, 0x246, entry_rsp - 0x16c8, [0; 6], [0; 6]),
        // Bionic repeats this exact mmap after naming the first page.
        // The second request has its own ticket and remains suspended.
        23 | 25 => (
            9,
            0x600b_c678,
            0x246,
            entry_rsp - 0x1708,
            [0, memory_frame_size, 3, 0x22, 0xffff_ffff, 0],
            [0; 6],
        ),
        // Bionic requests a name for the new page at the same stack depth as mmap.
        24 => (
            157,
            0x600b_be18,
            0x246,
            entry_rsp - 0x1708,
            [
                0x5356_4d41,
                0,
                allocator_base,
                memory_frame_size,
                allocator_name_address,
                0,
            ],
            [0; 6],
        ),
        _ => return Err("unexpected Android linker call".into()),
    };
    let committed = event != held;
    let result = match event {
        identity_reply | tid_reply | thread_reply => 1,
        mapping_reply => mapping_base,
        entropy_reply => 40,
        state_mapping_reply => state_base,
        stack_mapping_reply => stack_mapping_base,
        allocator_mapping_reply => allocator_base,
        _ => 0,
    };
    fields(
        call,
        boundary,
        &[
            ("scenario", scenario),
            ("sequence", sequence),
            ("number", number),
            ("arg0", arguments[0]),
            ("arg1", arguments[1]),
            ("arg2", arguments[2]),
            ("arg3", arguments[3]),
            ("arg4", arguments[4]),
            ("arg5", arguments[5]),
            ("instruction_pointer", syscall + 2),
            ("syscall_instruction", syscall),
            ("stack_pointer", rsp),
            ("rcx", syscall + 2),
            ("r11", r11),
            ("fs_base", if sequence == 1 { 0 } else { tcb }),
            ("result_bits", result),
        ],
        &[
            ("returned_to_caller", committed),
            ("linux_exit_observed", false),
            ("syscall_bytes_verified", true),
        ],
        &[],
    )?;
    verify_boundary_hardware(call, plan, source)?;
    if sequence == 16 {
        verify_relro_mapping(plan)?;
    }
    if committed {
        if event == fs_reply {
            verify_fs_reply(evidence, scenario)?;
        } else if event == mapping_reply {
            verify_mapping_reply(evidence, scenario)?;
        } else if event == tid_reply {
            verify_tid_reply(evidence, run)?;
        } else if event == access_reply {
            verify_access_reply(evidence, scenario, plan, source)?;
        } else if event == entropy_reply {
            verify_entropy_reply(evidence, scenario)?;
        } else if event == state_mapping_reply {
            verify_state_mapping_reply(evidence, scenario)?;
        } else if matches!(event, stack_mapping_reply | allocator_mapping_reply) {
            verify_projected_mapping_reply(evidence, event, scenario)?;
        } else if event == stack_guard_reply {
            verify_stack_guard_reply(evidence, scenario)?;
        } else if event == altstack_reply {
            verify_altstack_reply(evidence, scenario)?;
        } else if matches!(
            event,
            stack_name_reply | bss_name_reply | allocator_name_reply
        ) {
            verify_projected_name_reply(evidence, event, run, plan, source)?;
        } else if matches!(event, relro_reply | globals_reply) {
            verify_protection_reply(evidence, event, run, sequence, arguments)?;
        } else if event == vma_name_reply {
            verify_vma_name_reply(evidence, run, plan, source)?;
        } else if matches!(event, scheduler_reply | thread_reply) {
            // sched_getscheduler takes one pid and returns SCHED_OTHER.
            // Both gettid calls take no arguments and return the same
            // identity as the registered word.
            let (rejected, count) = if event == thread_reply {
                (2, 0)
            } else {
                (1, 1)
            };
            fields(
                evidence,
                event,
                &[
                    ("scenario", scenario),
                    ("sequence", sequence),
                    ("result_bits", result),
                    ("rejected_result", rejected),
                    ("completion_rejections", 1),
                    ("fs_base", tcb),
                    ("argument_count", count),
                ],
                &[("frame_projected", true), ("pending_preserved", true)],
                reply_witness,
            )?;
        } else {
            // getpid and the second gettid reject the spent FS and TID
            // stage tokens respectively before accepting their scalar result.
            let rejected_token = match sequence {
                2 => 1,
                3 => 0,
                6 => 5,
                _ => return Err("unexpected Android identity reply".into()),
            };
            fields(
                evidence,
                identity_reply,
                &[
                    ("scenario", scenario),
                    ("sequence", sequence),
                    ("result_bits", result),
                    ("rejected_token", rejected_token),
                    ("completion_rejections", u64::from(rejected_token != 0)),
                    ("fs_base", tcb),
                ],
                &[("pending_preserved", true), ("stage_cleared", true)],
                reply_witness,
            )?;
        }
        // Each fresh scheduler generation assigns two handoff tickets per
        // call. A refused completion must not consume another ticket.
        let tickets = |seq| words(&[scenario + 1, 0, 2 * seq - 1, 2 * seq]);
        require_string(evidence, event, "correlation_hex", &tickets(sequence))?;
        require_string(
            evidence,
            event,
            "next_correlation_hex",
            &tickets(sequence + 1),
        )?;
    } else if sequence >= 11 {
        let argument_count = match sequence {
            11 => 1,
            12 | 23 | 25 => 6,
            13 | 16 | 18 => 3,
            14 => 2,
            15 => {
                verify_retained_name(plan, source, altstack_name_address, altstack_name)?;
                5
            }
            17 => {
                verify_retained_name(plan, source, bss_name_address, bss_name)?;
                5
            }
            21 => 0,
            24 => {
                verify_retained_name(plan, source, allocator_name_address, allocator_name)?;
                5
            }
            _ => return Err("unexpected projected Android request".into()),
        };
        fields(
            evidence,
            held,
            &[
                ("scenario", scenario),
                ("sequence", sequence),
                ("argument_count", argument_count),
            ],
            &[("pending_preserved", true), ("frame_projected", true)],
            &["request_hex", "frame_before_hex", "frame_after_hex"],
        )?;
    } else {
        if sequence == 10 {
            // The ninth launch still stops before the naming response.
            verify_retained_name(plan, source, state_name_address, state_name)?;
        }
        fields(
            evidence,
            held,
            &[("scenario", scenario), ("sequence", sequence)],
            &[("pending_preserved", true)],
            &["request_hex", "frame_before_hex", "frame_after_hex"],
        )?;
    }
    let request =
        invocation::new(sequence, number, arguments).map_err(|_| "invalid Android request")?;
    require_string(evidence, event, "request_hex", &hex(request.encode()))?;
    let mut frame = reply_frame(evidence, "frame_before_hex")?;
    verify_frame_boundary(&frame, call)?;
    // RBX, RBP and R12..R15 are not in the public syscall tuple. Verify
    // these separately so editing both frame copies cannot hide a change.
    if [
        frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
    ] != saved
    {
        return Err("Android saved registers differ from linker startup".into());
    }
    if committed {
        frame[0] = result;
    }
    if frame != reply_frame(evidence, "frame_after_hex")? {
        return Err(format!(
            "{event} changed the caller frame outside the permitted result"
        ));
    }
    Ok(())
}

fn hex(bytes: impl IntoIterator<Item = u8>) -> String {
    bytes
        .into_iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn words(values: &[u64]) -> String {
    hex(values.iter().flat_map(|word| word.to_le_bytes()))
}

fn verify_fs_reply(reply: &structured_record, scenario: u64) -> Result<(), String> {
    fields(
        reply,
        fs_reply,
        &[
            ("scenario", scenario),
            ("sequence", 1),
            ("stage_token", 1),
            ("result_bits", 0),
            ("fs_before", 0),
            ("fs_after", tcb),
            ("retired_fs", tcb),
            ("rejected_base", 0x4000_0000),
            ("stage_attempts", 2),
            ("stage_rejections", 1),
            ("rejected_token", 2),
            ("completion_rejections", 1),
            ("zero_task_entries", 0b110), // Peer and Veil both entered with FS zero.
            ("read_sequence", 1),
            ("read_address", tcb),
            ("read_bytes", 72),
        ],
        &[
            ("readback_verified", true),
            ("copy_cleared", true),
            ("witness_revalidated", true),
            ("refusals_preserved", true),
            ("stage_cleared", true),
        ],
        &[
            "request_hex",
            "frame_before_hex",
            "frame_after_hex",
            "correlation_hex",
            "next_correlation_hex",
            "stack_hex",
        ],
    )?;
    // Bionic stores self, main_thread and zero_dtv at offsets 0, 8 and 64.
    require_string(
        reply,
        fs_reply,
        "stack_hex",
        &words(&[tcb, 0x6019_d088, 0, 0, 0, 0, 0, 0, 0x6001_5058]),
    )
}

fn verify_mapping_reply(reply: &structured_record, scenario: u64) -> Result<(), String> {
    fields(
        reply,
        mapping_reply,
        &[
            ("scenario", scenario),
            ("sequence", 4),
            ("result_bits", mapping_base),
            ("byte_length", 0x3000),
            ("stage_token", 4),
            ("stage_attempts", 3),
            ("stage_rejections", 2),
            ("completion_rejections", 1),
            ("rejected_base", mapping_base + 0x1000),
            ("fs_base", tcb),
            ("added_data_frames", 3),
            ("added_table_frames", 4),
            ("added_leases", 2),
            ("stack_pointer_value", mapping_base),
            ("thread_pointer_value", mapping_base),
        ],
        &[
            ("zero_verified", true),
            ("writable", true),
            ("nonexecutable", true),
            ("seam_verified", true),
            ("guard_refused", true),
            ("withdrawn", true),
            ("resources_restored", true),
            ("pending_preserved", true),
        ],
        reply_witness,
    )
}

fn verify_tid_reply(reply: &structured_record, run: lifetime) -> Result<(), String> {
    fields(
        reply,
        tid_reply,
        &[
            ("scenario", run.scenario),
            ("sequence", 5),
            ("result_bits", 1),
            ("address", tid_address),
            ("byte_length", 4),
            ("stage_token", 5),
            ("stage_attempts", 3),
            ("stage_rejections", 2),
            ("rejected_address", mapping_base),
            ("completion_rejections", 2),
            ("rejected_token", 4),
            ("rejected_result", 2),
            ("fs_base", tcb),
            ("region_start", 0x6018_c000),
            ("region_end", 0x601a_9000),
            ("word_before", 1),
            ("word_at_commit", 1),
            ("word_at_retirement", 1),
            ("retired_sequence", run.returns + 1),
        ],
        &[
            ("writable", true),
            ("nonexecutable", true),
            ("original_owner", true),
            ("pending_preserved", true),
            ("pointers_preserved", true),
            ("registration_retired", true),
            ("stage_cleared", true),
        ],
        reply_witness,
    )
}

fn verify_access_reply(
    reply: &structured_record,
    scenario: u64,
    plan: &[u64; plan_word_count],
    source: &[u8],
) -> Result<(), String> {
    fields(
        reply,
        access_reply,
        &[
            ("scenario", scenario),
            ("sequence", 7),
            ("result_bits", 0),
            ("fs_base", tcb),
            ("read_address", access_address),
            ("read_bytes", access_path.len() as u64),
            ("read_attempts", 3),
            ("read_rejections", 2),
            ("rejected_sequence", 6),
            ("rejected_address", mapping_base),
            ("rejected_token", 5),
            ("completion_rejections", 1),
        ],
        &[
            ("readback_verified", true),
            ("destination_preserved", true),
            ("source_revalidated", true),
            ("copy_cleared", true),
            ("pending_preserved", true),
            ("stage_cleared", true),
        ],
        &[
            "request_hex",
            "frame_before_hex",
            "frame_after_hex",
            "correlation_hex",
            "next_correlation_hex",
            "path_hex",
        ],
    )?;
    let path = retained_path_hex(plan, source, access_address, access_path)?;
    require_string(reply, access_reply, "path_hex", &path)
}

fn verify_entropy_reply(reply: &structured_record, scenario: u64) -> Result<(), String> {
    // The receipt attests to a private write. The strict field list
    // permits only metadata and the normal register and ticket evidence.
    fields(
        reply,
        entropy_reply,
        &[
            ("scenario", scenario),
            ("sequence", 8),
            ("result_bits", 40),
            ("address", entropy_address),
            ("byte_length", 40),
            ("fs_base", tcb),
            ("stage_token", 8),
            ("stage_attempts", 4),
            ("stage_rejections", 3),
            ("rejected_sequence", 7),
            ("rejected_address", mapping_base),
            ("completion_rejections", 2),
            ("rejected_token", 7),
            ("rejected_result", 39),
        ],
        &[
            ("stack_owned", true),
            ("pending_preserved", true),
            ("readback_verified", true),
            ("before_preserved", true),
            ("stage_cleared", true),
        ],
        &[
            "request_hex",
            "frame_before_hex",
            "frame_after_hex",
            "correlation_hex",
            "next_correlation_hex",
            "provider",
        ],
    )?;
    require_string(reply, entropy_reply, "provider", "rdrand")
}

fn verify_state_mapping_reply(reply: &structured_record, scenario: u64) -> Result<(), String> {
    fields(
        reply,
        state_mapping_reply,
        &[
            ("scenario", scenario),
            ("sequence", 9),
            ("result_bits", state_base),
            ("byte_length", 1104),
            ("rounded_bytes", 4096),
            ("stage_token", 9),
            ("stage_attempts", 3),
            ("stage_rejections", 2),
            ("rejected_length", 4096),
            ("completion_rejections", 1),
            ("rejected_base", mapping_base),
            ("fs_base", tcb),
            ("added_data_frames", 1),
            ("added_table_frames", 4),
            ("added_leases", 2),
            ("thread_mapping_base", mapping_base),
        ],
        &[
            ("zero_verified", true),
            ("writable", true),
            ("nonexecutable", true),
            ("guard_refused", true),
            ("thread_mapping_preserved", true),
            ("withdrawn", true),
            ("resources_restored", true),
            ("pending_preserved", true),
        ],
        reply_witness,
    )
}

fn verify_projected_mapping_reply(
    reply: &structured_record,
    event: &str,
    scenario: u64,
) -> Result<(), String> {
    let (sequence, base, pages, rejected_length, rejected_base) = match event {
        stack_mapping_reply => (12, stack_mapping_base, 12, 16384, state_base),
        allocator_mapping_reply => (23, allocator_base, 1, 8192, stack_mapping_base),
        _ => return Err("unexpected Android mapping reply".into()),
    };
    let length = pages * memory_frame_size;
    let mut numbers = vec![
        ("scenario", scenario),
        ("sequence", sequence),
        ("result_bits", base),
        ("byte_length", length),
        ("rounded_bytes", length),
        ("stage_token", sequence),
        ("stage_attempts", 3),
        ("stage_rejections", 2),
        ("rejected_length", rejected_length),
        ("completion_rejections", 1),
        ("rejected_base", rejected_base),
        ("fs_base", tcb),
        ("added_data_frames", pages),
        ("added_table_frames", 4),
        ("added_leases", 2),
        ("thread_mapping_base", mapping_base),
        ("state_mapping_base", state_base),
        ("argument_count", 6),
    ];
    let mut flags = vec![
        ("zero_verified", true),
        ("writable", true),
        ("nonexecutable", true),
        ("guard_refused", true),
        ("thread_mapping_preserved", true),
        ("state_mapping_preserved", true),
        ("withdrawn", true),
        ("resources_restored", true),
        ("pending_preserved", true),
        ("frame_projected", true),
    ];
    if event == allocator_mapping_reply {
        numbers.push(("stack_mapping_base", stack_mapping_base));
        flags.push(("stack_mapping_preserved", true));
    }
    fields(reply, event, &numbers, &flags, reply_witness)
}

fn verify_stack_guard_reply(reply: &structured_record, scenario: u64) -> Result<(), String> {
    fields(
        reply,
        stack_guard_reply,
        &[
            ("scenario", scenario),
            ("sequence", 13),
            ("result_bits", 0),
            ("address", stack_mapping_base),
            ("byte_length", 16384),
            ("protection", 0),
            ("protected_pages", 4),
            ("writable_pages", 8),
            ("rejected_result", 1),
            ("completion_rejections", 1),
            ("fs_base", tcb),
            ("argument_count", 3),
        ],
        &[
            ("frame_projected", true),
            ("pending_preserved", true),
            ("resources_restored", true),
            ("thread_mapping_preserved", true),
            ("state_mapping_preserved", true),
            ("nonexecutable", true),
            ("guard_refused", true),
            ("suffix_verified", true),
        ],
        reply_witness,
    )
}

fn verify_altstack_reply(reply: &structured_record, scenario: u64) -> Result<(), String> {
    fields(
        reply,
        altstack_reply,
        &[
            ("scenario", scenario),
            ("sequence", 14),
            ("result_bits", 0),
            ("descriptor_address", altstack_descriptor),
            ("descriptor_bytes", 24),
            ("address", altstack_base),
            ("byte_length", altstack_bytes),
            ("flags", 0),
            ("rejected_result", 1),
            ("completion_rejections", 1),
            ("fs_base", tcb),
            ("argument_count", 2),
        ],
        &[
            ("frame_projected", true),
            ("pending_preserved", true),
            ("guard_preserved", true),
            ("descriptor_verified", true),
            ("registered", true),
            ("retired", true),
            ("resources_restored", true),
        ],
        reply_witness,
    )
}

fn verify_projected_name_reply(
    reply: &structured_record,
    event: &str,
    run: lifetime,
    plan: &[u64; plan_word_count],
    source: &[u8],
) -> Result<(), String> {
    let mut flags = vec![
        ("frame_projected", true),
        ("pending_preserved", true),
        ("owner_verified", true),
        ("name_revalidated", true),
        ("name_retired", true),
        ("guard_preserved", true),
        ("registration_preserved", true),
        ("state_name_preserved", true),
        ("resources_restored", true),
    ];
    let (sequence, address, length, label_address, label) = match event {
        stack_name_reply => (
            15,
            altstack_base,
            altstack_bytes,
            altstack_name_address,
            altstack_name,
        ),
        bss_name_reply => {
            flags.extend([
                ("stack_name_preserved", true),
                ("relro_preserved", true),
                ("initialized_page_excluded", true),
                ("contents_preserved", true),
                ("adjacent_writable", true),
            ]);
            (17, bss_base, bss_bytes, bss_name_address, bss_name)
        }
        allocator_name_reply => {
            flags.extend([
                ("stack_name_preserved", true),
                ("bss_name_preserved", true),
                ("relro_preserved", true),
                ("globals_preserved", true),
            ]);
            (
                24,
                allocator_base,
                memory_frame_size,
                allocator_name_address,
                allocator_name,
            )
        }
        _ => return Err("unexpected projected Android name reply".into()),
    };
    fields(
        reply,
        event,
        &[
            ("scenario", run.scenario),
            ("sequence", sequence),
            ("result_bits", 0),
            ("address", address),
            ("byte_length", length),
            ("name_address", label_address),
            ("name_bytes", label.len() as u64),
            ("rejected_result", 1),
            ("completion_rejections", 1),
            ("retired_sequence", run.returns + 1),
            ("fs_base", tcb),
            ("argument_count", 5),
        ],
        &flags,
        &[
            "request_hex",
            "frame_before_hex",
            "frame_after_hex",
            "correlation_hex",
            "next_correlation_hex",
            "name_hex",
        ],
    )?;
    let name = retained_path_hex(plan, source, label_address, label)?;
    require_string(reply, event, "name_hex", &name)
}

fn verify_protection_reply(
    reply: &structured_record,
    event: &str,
    run: lifetime,
    sequence: u64,
    [address, length, protection, ..]: [u64; 6],
) -> Result<(), String> {
    let mut flags = vec![
        ("frame_projected", true),
        ("pending_preserved", true),
        ("owner_verified", true),
        ("contents_preserved", true),
        ("write_denied", protection == 1),
        ("adjacent_writable", true),
        ("names_preserved", true),
        ("registration_preserved", true),
        ("guard_preserved", true),
        ("permissions_restored", true),
        ("resources_restored", true),
    ];
    let count = if event == globals_reply {
        flags.push(("relro_preserved", true));
        "affected_pages"
    } else {
        "protected_pages"
    };
    fields(
        reply,
        event,
        &[
            ("scenario", run.scenario),
            ("sequence", sequence),
            ("result_bits", 0),
            ("address", address),
            ("byte_length", length),
            ("protection", protection),
            (count, length / memory_frame_size),
            ("rejected_result", 1),
            ("completion_rejections", 1),
            ("retired_sequence", run.returns + 1),
            ("fs_base", tcb),
            ("argument_count", 3),
        ],
        &flags,
        reply_witness,
    )
}

// The plan was rebuilt from the pinned ELF pair. The first RW/NX
// interpreter segment covers GNU_RELRO. The next has one initialized
// page followed by precisely the zero-fill suffix named by Bionic.
fn verify_relro_mapping(plan: &[u64; plan_word_count]) -> Result<(), String> {
    for (owner, base, limit, initialized) in [
        (6, relro_base, relro_base + relro_bytes, 0x97b8),
        (7, data_base, bss_base + bss_bytes, memory_frame_size),
    ] {
        for (index, region) in plan[16..43].chunks_exact(3).enumerate() {
            let end = region[1]
                .checked_mul(memory_frame_size)
                .and_then(|bytes| region[0].checked_add(bytes))
                .ok_or("Android RELRO mapping extent overflow")?;
            if index == owner {
                if region[0] != base || end != limit || region[2] != 3 {
                    return Err(
                        "Android RELRO or data mapping differs from the initial RW/NX owner".into(),
                    );
                }
            } else if region[1] != 0 && region[0] < limit && base < end {
                return Err("Android RELRO or data mapping has overlapping owners".into());
            }
        }
        for (index, span) in plan[43..70].chunks_exact(3).enumerate() {
            let end = span[0]
                .checked_add(span[2])
                .ok_or("Android initialized extent overflow")?;
            if index == owner {
                if span[0] != base
                    || span[2] != initialized
                    || span[1]
                        .checked_add(span[2])
                        .is_none_or(|offset| offset > plan[2])
                {
                    return Err(
                        "Android RELRO or data segment has different initialized bytes".into(),
                    );
                }
            } else if span[2] != 0 && span[0] < limit && base < end {
                return Err("Android RELRO or data segment has overlapping source spans".into());
            }
        }
    }
    Ok(())
}

fn verify_vma_name_reply(
    reply: &structured_record,
    run: lifetime,
    plan: &[u64; plan_word_count],
    source: &[u8],
) -> Result<(), String> {
    fields(
        reply,
        vma_name_reply,
        &[
            ("scenario", run.scenario),
            ("sequence", 10),
            ("result_bits", 0),
            ("address", state_base),
            ("byte_length", 1104),
            ("name_address", state_name_address),
            ("name_bytes", state_name.len() as u64),
            ("rejected_result", 1),
            ("completion_rejections", 1),
            ("retired_sequence", run.returns + 1),
            ("fs_base", tcb),
        ],
        &[
            ("pending_preserved", true),
            ("owner_verified", true),
            ("name_revalidated", true),
            ("name_retired", true),
            ("stack_guard_verified", true),
        ],
        &[
            "request_hex",
            "frame_before_hex",
            "frame_after_hex",
            "correlation_hex",
            "next_correlation_hex",
            "name_hex",
        ],
    )?;
    // Independently bind the copy to the complete initialized label,
    // including its NUL, in the retained read-only linker image.
    let name = retained_path_hex(plan, source, state_name_address, state_name)?;
    require_string(reply, vma_name_reply, "name_hex", &name)
}

fn verify_retirement(record: &structured_record, run: lifetime) -> Result<(), String> {
    fields(
        record,
        passed,
        &[
            ("scenario", run.scenario),
            ("raw_calls", run.returns + 1),
            ("caller_returns", run.returns),
            ("native_calls", run.native_calls),
            ("last_committed_sequence", run.returns),
            ("retired_tasks", 3),
            ("data_pages", 980),
            ("table_frames", 28),
            ("leases", 22),
        ],
        &[
            ("peer_survived", true),
            ("request_cleared", true),
            ("source_cleared", true),
            ("tls_cleared", true),
            ("cpu_restored", true),
            ("resources_restored", true),
        ],
        &[],
    )
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fixture as linux_fixture, frame_hex};
    use super::*;

    // Independent register snapshots from the pinned launch. Build both the
    // raw record and the wire packet from these words, without using the
    // production invocation encoder or its expected-call table.
    fn snapshot(seq: u64) -> [u64; 22] {
        let (number, ip, flags, sp, args, saved) = match seq {
            1 | 2 => {
                let (number, ip, flags) = if seq == 1 {
                    (158, 0x600b_d457, 0x246)
                } else {
                    (39, 0x600b_c017, 0x217)
                };
                (
                    number,
                    ip,
                    flags,
                    0x7fff_0000_fac8,
                    [0x1002, 0x7fff_0000_fe28, 0, 0, 0, 0],
                    [
                        0x7fff_0000_fea0,
                        0x7fff_0000_faf0,
                        0,
                        0,
                        0x7fff_0000_fe28,
                        0x7fff_0000_ff20,
                    ],
                )
            }
            3 => (
                186,
                0x600a_39c8,
                0x246,
                0x7fff_0000_fa78,
                [10, 1, 0, 10, 0x1a8101, 0],
                [0x6019_f488, 0x7fff_0000_fab0, 0, 0x6000_0900, 0, 0],
            ),
            4 => (
                9,
                0x600b_c67a,
                0x246,
                0x7fff_0000_e918,
                [0, 12288, 3, 34, 4294967295, 0],
                [
                    0x6019_f480,
                    0x7fff_0000_e930,
                    0x6001_b028,
                    0x6000_0948,
                    0x6019_f488,
                    0x6000_0040,
                ],
            ),
            5 => (
                218,
                0x600b_d397,
                0x213,
                0x7fff_0000_e938,
                [0x6019_d098, 4294967296, 3, 34, 4294967295, 0],
                [
                    0x7fff_0000_fe28,
                    0x7fff_0000_e960,
                    0x6001_b028,
                    0x6000_0948,
                    0x7fff_0000_fb00,
                    0x6000_0040,
                ],
            ),
            6 => (
                186,
                0x600a_39c8,
                0x246,
                0x7fff_0000_e8d8,
                [8, 1, 0, 4294967295, 0, 0x6019_c8b8],
                [
                    0x6019_c8b8,
                    0x7fff_0000_e910,
                    0x6001_b028,
                    0x6000_0900,
                    0,
                    0x6019_d0a0,
                ],
            ),
            7 => (
                269,
                0x600b_c457,
                0x246,
                0x7fff_0000_e918,
                [4294967196, 0x6000_ab26, 4, 4294967295, 1, 0x6019_c8b8],
                [
                    0x6019_d080,
                    0x7fff_0000_e930,
                    0x6001_b028,
                    0x6000_0948,
                    8,
                    0x6019_d0a0,
                ],
            ),
            8 => (
                318,
                0x600b_d4d7,
                0x206,
                0x7fff_0000_e838,
                [0x7fff_0000_e8c0, 40, 1, 4294967295, 1, 0x6019_c8b8],
                [
                    0x6019_d388,
                    0x7fff_0000_e8a0,
                    40,
                    40,
                    0x7fff_0000_e8c0,
                    0x7fff_0000_e8c0,
                ],
            ),
            9 => (
                9,
                0x600b_c67a,
                0x246,
                0x7fff_0000_e8a8,
                [0, 1104, 3, 34, 4294967295, 0],
                [
                    8,
                    0x7fff_0000_e900,
                    0x6001_b028,
                    0x6000_0948,
                    0x6019_d080,
                    0x6019_d0a0,
                ],
            ),
            10 => (
                157,
                0x600b_be1a,
                0x246,
                0x7fff_0000_e8a8,
                [1398164801, 0, 5368709120, 1104, 0x6000_1789, 0],
                [
                    8,
                    0x7fff_0000_e900,
                    0x6001_b028,
                    0x6000_0948,
                    5368709120,
                    0x6019_d0a0,
                ],
            ),
            11 => (145, 0x600b_cef7, 0x246, 0x7fff_0000_e908, [0; 6], [0; 6]),
            12 => (
                9,
                0x600b_c67a,
                0x246,
                0x7fff_0000_e928,
                [0, 49152, 3, 34, 4294967295, 0],
                [0; 6],
            ),
            13 => (
                10,
                0x600b_c097,
                0x246,
                0x7fff_0000_e928,
                [6442450944, 16384, 0, 0, 0, 0],
                [0; 6],
            ),
            14 => (
                131,
                0x600b_be77,
                0x246,
                0x7fff_0000_e928,
                [0x7fff_0000_e930, 0, 0, 0, 0, 0],
                [0; 6],
            ),
            15 => (
                157,
                0x600b_be1a,
                0x246,
                0x7fff_0000_e928,
                [1398164801, 0, 6442467328, 32768, 1610648006, 0],
                [0; 6],
            ),
            16 => (
                10,
                0x600b_c097,
                0x206,
                0x7fff_0000_e8b8,
                [1612185600, 40960, 1, 0, 0, 0],
                [0; 6],
            ),
            17 => (
                157,
                0x600b_be1a,
                0x246,
                0x7fff_0000_e908,
                [1398164801, 0, 1612238848, 114688, 1610667128, 0],
                [0; 6],
            ),
            18 => (
                10,
                0x600b_c097,
                0x246,
                0x7fff_0000_e928,
                [0x6019_8000, 16384, 1, 0, 0, 0],
                [0; 6],
            ),
            19 => (
                10,
                0x600b_c097,
                0x202,
                0x7fff_0000_e948,
                [1612283904, 16384, 3, 0, 0, 0],
                [0; 6],
            ),
            20 => (
                10,
                0x600b_c097,
                0x202,
                0x7fff_0000_e948,
                [1612283904, 16384, 1, 0, 0, 0],
                [0; 6],
            ),
            21 => (186, 0x600a_39c8, 0x246, 0x7fff_0000_e898, [0; 6], [0; 6]),
            22 => (186, 0x600a_39c8, 0x246, 0x7fff_0000_e838, [0; 6], [0; 6]),
            23 | 25 => (
                9,
                0x600b_c67a,
                0x246,
                0x7fff_0000_e7f8,
                [0, 4096, 3, 34, 4294967295, 0],
                [0; 6],
            ),
            24 => (
                157,
                0x600b_be1a,
                0x246,
                0x7fff_0000_e7f8,
                [1398164801, 0, 7516192768, 4096, 1610650630, 0],
                [0; 6],
            ),
            _ => unreachable!(),
        };
        let [rbx, rbp, r12, r13, r14, r15] = saved;
        let [di, si, dx, r10, r8, r9] = args;
        [
            number, rbx, ip, dx, rbp, si, di, r8, r9, r10, flags, r12, r13, r14, r15, 0x100, 0, ip,
            0x33, flags, sp, 0x2b,
        ]
    }

    // Independent launch history for the fixture and mutation tests.
    // Each row gives the scenario, incarnation, raw calls and native operations.
    const launches: &[(u64, u64, u64, u64)] = &[
        (0, 1, 1, 5),
        (1, 2, 2, 11),
        (2, 3, 4, 16),
        (3, 4, 5, 22),
        (4, 5, 6, 29),
        (5, 6, 7, 32),
        (6, 7, 8, 38),
        (7, 8, 9, 46),
        (8, 9, 10, 52),
        (9, 10, 11, 55),
        (10, 11, 12, 58),
        (11, 12, 13, 64),
        (12, 13, 14, 67),
        (13, 14, 15, 71),
        (14, 15, 16, 74),
        (15, 16, 17, 77),
        (16, 17, 18, 80),
        (17, 18, 21, 89),
        (18, 19, 23, 95),
        (19, 20, 24, 101),
        (20, 21, 25, 104),
    ];

    // Each launch emits ready, all boundaries, one record per call and
    // passed. Walk every occurrence instead of hardcoding row numbers
    // for each earlier syscall whenever another launch is added.
    fn call_rows(sequence: usize) -> impl Iterator<Item = (usize, usize)> {
        let mut first = 8;
        launches.iter().filter_map(move |&(_, _, raw, _)| {
            let count = raw as usize;
            let call = first + sequence;
            first += 2 * count + 2;
            (sequence <= count).then_some((call, call + count))
        })
    }

    // For these calls the first appearance is held with RAX unchanged.
    // Later appearances return zero. Neither may return the refused 1.
    fn wrong_rax(sequence: usize, number: u64) -> impl Iterator<Item = (usize, u64, u64)> {
        call_rows(sequence)
            .enumerate()
            .flat_map(move |(launch, (_, reply))| {
                let (old, new) = if launch == 0 {
                    (number, 0)
                } else {
                    (0, number)
                };
                [(reply, old, new), (reply, old, 1)]
            })
    }

    fn fixture() -> (String, [u64; plan_word_count], Vec<u8>) {
        let mut source = vec![0x90; 338];
        source[0..2].copy_from_slice(&[0x0f, 0x05]); // gettid
        source.extend_from_slice(b"arc4random data\0");
        source.extend_from_slice(b":/dev/urandom\0");
        source.extend_from_slice(&[0x90; 3]);
        source.extend_from_slice(b"thread signal stack\0");
        source.extend_from_slice(b".bss\0");
        // Consolidate the other ten stubs into one initialized span so
        // the fixture can model both interpreter data segments as well.
        let code = source.len();
        source.resize(code + 0x16c0, 0x90);
        for offset in [
            0, 0x5d, 0x1fd, 0x27d, 0x63d, 0x860, 0x10dd, 0x157d, 0x163d, 0x16bd,
        ] {
            source[code + offset..code + offset + 2].copy_from_slice(&[0x0f, 0x05]);
        }
        let relro = source.len() as u64;
        let data = relro + 0xc000;
        source.resize(data as usize + 4096, 0);
        let allocator_label = source.len() as u64;
        source.extend_from_slice(b"bionic_alloc_small_objects\0");
        let source_bytes = source.len() as u64;
        let hash = linux_loader_entry_artifact::fnv64(&source);
        let mut plan = [0; plan_word_count];
        plan[2..6].copy_from_slice(&[source_bytes, hash, 0x6004_4000, 0x7fff_0000_ff00]);
        plan[12..16].copy_from_slice(&[0x4000_4600, 0x4000_0040, 0x6000_0000, 0x4000_d000]);
        plan[16..22].copy_from_slice(&[0x6000_a000, 1, 1, 0x6000_1000, 1, 1]);
        plan[22..25].copy_from_slice(&[0x6000_8000, 1, 1]);
        plan[25..28].copy_from_slice(&[0x6000_d000, 1, 1]);
        plan[28..31].copy_from_slice(&[0x6000_9000, 1, 1]);
        plan[34..40].copy_from_slice(&[0x6018_0000, 10, 3, 0x6018_c000, 29, 3]);
        plan[43..70].copy_from_slice(&[
            0x6000_ab25,
            354,
            14,
            0x6000_1789,
            338,
            16,
            0x600a_39c6,
            0,
            3,
            0x6000_89c6,
            371,
            20,
            0x600b_be18,
            code as u64,
            0x16c0,
            0x6000_d478,
            391,
            5,
            0x6018_0000,
            relro,
            0x97b8,
            0x6018_c000,
            data,
            4096,
            0x6000_9406,
            allocator_label,
            27,
        ]);
        plan[72..74].copy_from_slice(&[0x600a_39c6, 0x600b_d4d8]);
        let mut lines = linux_fixture()
            .0
            .lines()
            .take(8)
            .map(str::to_owned)
            .collect::<Vec<_>>();
        for &(scenario, incarnation, raw, calls) in launches {
            let returns = raw - 1;
            lines.push(format!(
                r#"{{"schema":1,"event":"{ready}","level":"info","scenario":{scenario},"incarnation":{incarnation},"caller_task":1,"caller_generation":1,"veil_task":3,"veil_generation":1,"tasks":3,"regions":9,"user_pages":438,"source_bytes":{source_bytes},"source_fnv64":{hash},"file_source_bytes":0,"file_source_fnv64":0,"file_source_pages":0,"initial_rip":{},"initial_rsp":{},"main_entry":{},"main_phdr":{},"interpreter_bias":{},"break_start":{},"source_kind":"privileged_fw_cfg","policy":"userspace","cpu":"GenuineIntel"}}"#,
                plan[4], plan[5], plan[12], plan[13], plan[14], plan[15],
            ));
            let mut evidence = Vec::new();
            for seq in 1..=raw {
                let mut frame = snapshot(seq);
                let number = frame[0];
                let args = [frame[6], frame[5], frame[3], frame[9], frame[7], frame[8]];
                let ip = frame[17];
                let fs = if seq == 1 { 0 } else { 0x7fff_0000_fe28_u64 };
                let returned = seq < raw;
                let result = match (returned, seq) {
                    (true, 2 | 3 | 5 | 6 | 21 | 22) => 1,
                    (true, 4) => 4294967296,
                    (true, 8) => 40,
                    (true, 9) => 5368709120,
                    (true, 12) => 6442450944,
                    (true, 23) => 7516192768,
                    _ => 0,
                };
                lines.push(format!(
                    r#"{{"schema":1,"event":"{boundary}","level":"info","scenario":{scenario},"sequence":{seq},"number":{number},"arg0":{},"arg1":{},"arg2":{},"arg3":{},"arg4":{},"arg5":{},"instruction_pointer":{ip},"syscall_instruction":{},"stack_pointer":{},"rcx":{ip},"r11":{},"fs_base":{fs},"result_bits":{result},"returned_to_caller":{returned},"linux_exit_observed":false,"syscall_bytes_verified":true}}"#,
                    args[0],args[1],args[2],args[3],args[4],args[5],ip - 2,frame[20],frame[10],
                ));
                let request = hex([
                    0x0050_0001_5256_4e41,
                    seq,
                    number,
                    args[0],
                    args[1],
                    args[2],
                    args[3],
                    args[4],
                    args[5],
                    0,
                ]
                .into_iter()
                .flat_map(u64::to_le_bytes));
                let before = frame_hex(&frame);
                if returned {
                    frame[0] = result;
                }
                let witness = format!(
                    r#""request_hex":"{request}","frame_before_hex":"{before}","frame_after_hex":"{}""#,
                    frame_hex(&frame)
                );
                if !returned {
                    let projection = match seq {
                        21 => r#","argument_count":0,"frame_projected":true"#,
                        11 => r#","argument_count":1,"frame_projected":true"#,
                        12 | 23 | 25 => r#","argument_count":6,"frame_projected":true"#,
                        13 | 16 | 18 => r#","argument_count":3,"frame_projected":true"#,
                        14 => r#","argument_count":2,"frame_projected":true"#,
                        15 | 17 | 24 => r#","argument_count":5,"frame_projected":true"#,
                        _ => "",
                    };
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{held}","level":"info","scenario":{scenario},"sequence":{seq},{witness},"pending_preserved":true{projection}}}"#,
                    ));
                    continue;
                }
                let [a, b, c, d] = match seq {
                    1 => [1, 2, 3, 4],
                    2 => [3, 4, 5, 6],
                    3 => [5, 6, 7, 8],
                    4 => [7, 8, 9, 10],
                    5 => [9, 10, 11, 12],
                    6 => [11, 12, 13, 14],
                    7 => [13, 14, 15, 16],
                    8 => [15, 16, 17, 18],
                    9 => [17, 18, 19, 20],
                    10 => [19, 20, 21, 22],
                    11 => [21, 22, 23, 24],
                    12 => [23, 24, 25, 26],
                    13 => [25, 26, 27, 28],
                    14 => [27, 28, 29, 30],
                    15 => [29, 30, 31, 32],
                    16 => [31, 32, 33, 34],
                    17 => [33, 34, 35, 36],
                    18 => [35, 36, 37, 38],
                    19 => [37, 38, 39, 40],
                    20 => [39, 40, 41, 42],
                    21 => [41, 42, 43, 44],
                    22 => [43, 44, 45, 46],
                    23 => [45, 46, 47, 48],
                    24 => [47, 48, 49, 50],
                    _ => unreachable!(),
                };
                let tickets = format!(
                    r#""correlation_hex":"{}","next_correlation_hex":"{}""#,
                    words(&[incarnation, 0, a, b]),
                    words(&[incarnation, 0, c, d]),
                );
                if seq == 1 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{fs_reply}","level":"info","scenario":{scenario},"sequence":1,"stage_token":1,"result_bits":0,"fs_before":0,"fs_after":140733193453096,"retired_fs":140733193453096,"rejected_base":1073741824,"stage_attempts":2,"stage_rejections":1,"rejected_token":2,"completion_rejections":1,"zero_task_entries":6,{witness},{tickets},"read_sequence":1,"read_address":140733193453096,"read_bytes":72,"readback_verified":true,"copy_cleared":true,"stack_hex":"28fe0000ff7f000088d0196000000000{}5850016000000000","witness_revalidated":true,"refusals_preserved":true,"stage_cleared":true}}"#,
                        "00".repeat(48),
                    ));
                } else if seq == 4 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{mapping_reply}","level":"info","scenario":{scenario},"sequence":4,"result_bits":4294967296,"byte_length":12288,"stage_token":4,"stage_attempts":3,"stage_rejections":2,"completion_rejections":1,"rejected_base":4294971392,"fs_base":140733193453096,"added_data_frames":3,"added_table_frames":4,"added_leases":2,"stack_pointer_value":4294967296,"thread_pointer_value":4294967296,{witness},{tickets},"zero_verified":true,"writable":true,"nonexecutable":true,"seam_verified":true,"guard_refused":true,"withdrawn":true,"resources_restored":true,"pending_preserved":true}}"#
                    ));
                } else if seq == 5 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{tid_reply}","level":"info","scenario":{scenario},"sequence":5,"result_bits":1,"address":1612304536,"byte_length":4,"stage_token":5,"stage_attempts":3,"stage_rejections":2,"rejected_address":4294967296,"completion_rejections":2,"rejected_token":4,"rejected_result":2,"fs_base":140733193453096,"region_start":1612234752,"region_end":1612353536,"word_before":1,"word_at_commit":1,"word_at_retirement":1,"retired_sequence":{raw},{witness},{tickets},"writable":true,"nonexecutable":true,"original_owner":true,"pending_preserved":true,"pointers_preserved":true,"registration_retired":true,"stage_cleared":true}}"#
                    ));
                } else if seq == 7 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{access_reply}","level":"info","scenario":{scenario},"sequence":7,"result_bits":0,"fs_base":140733193453096,"read_address":1610656550,"read_bytes":13,"read_attempts":3,"read_rejections":2,"rejected_sequence":6,"rejected_address":4294967296,"rejected_token":5,"completion_rejections":1,{witness},{tickets},"path_hex":"2f6465762f7572616e646f6d00","readback_verified":true,"destination_preserved":true,"source_revalidated":true,"copy_cleared":true,"pending_preserved":true,"stage_cleared":true}}"#
                    ));
                } else if seq == 8 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{entropy_reply}","level":"info","scenario":{scenario},"sequence":8,"result_bits":40,"address":140733193447616,"byte_length":40,"fs_base":140733193453096,"stage_token":8,"stage_attempts":4,"stage_rejections":3,"rejected_sequence":7,"rejected_address":4294967296,"completion_rejections":2,"rejected_token":7,"rejected_result":39,"provider":"rdrand",{witness},{tickets},"stack_owned":true,"pending_preserved":true,"readback_verified":true,"before_preserved":true,"stage_cleared":true}}"#
                    ));
                } else if seq == 9 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{state_mapping_reply}","level":"info","scenario":{scenario},"sequence":9,"result_bits":5368709120,"byte_length":1104,"rounded_bytes":4096,"stage_token":9,"stage_attempts":3,"stage_rejections":2,"rejected_length":4096,"completion_rejections":1,"rejected_base":4294967296,"fs_base":140733193453096,"added_data_frames":1,"added_table_frames":4,"added_leases":2,"thread_mapping_base":4294967296,{witness},{tickets},"zero_verified":true,"writable":true,"nonexecutable":true,"guard_refused":true,"thread_mapping_preserved":true,"withdrawn":true,"resources_restored":true,"pending_preserved":true}}"#
                    ));
                } else if seq == 10 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{vma_name_reply}","level":"info","scenario":{scenario},"sequence":10,"result_bits":0,"address":5368709120,"byte_length":1104,"name_address":1610618761,"name_bytes":16,"rejected_result":1,"completion_rejections":1,"retired_sequence":{raw},"fs_base":140733193453096,"name_hex":"6172633472616e646f6d206461746100",{witness},{tickets},"pending_preserved":true,"owner_verified":true,"name_revalidated":true,"name_retired":true,"stack_guard_verified":true}}"#
                    ));
                } else if seq == 11 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{scheduler_reply}","level":"info","scenario":{scenario},"sequence":11,"result_bits":0,"rejected_result":1,"completion_rejections":1,"fs_base":140733193453096,{witness},{tickets},"argument_count":1,"frame_projected":true,"pending_preserved":true}}"#
                    ));
                } else if seq == 12 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{stack_mapping_reply}","level":"info","scenario":{scenario},"sequence":12,"result_bits":6442450944,"byte_length":49152,"rounded_bytes":49152,"stage_token":12,"stage_attempts":3,"stage_rejections":2,"rejected_length":16384,"completion_rejections":1,"rejected_base":5368709120,"fs_base":140733193453096,"added_data_frames":12,"added_table_frames":4,"added_leases":2,"thread_mapping_base":4294967296,"state_mapping_base":5368709120,{witness},{tickets},"zero_verified":true,"writable":true,"nonexecutable":true,"guard_refused":true,"thread_mapping_preserved":true,"state_mapping_preserved":true,"withdrawn":true,"resources_restored":true,"pending_preserved":true,"argument_count":6,"frame_projected":true}}"#
                    ));
                } else if seq == 13 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{stack_guard_reply}","level":"info","scenario":{scenario},"sequence":13,"result_bits":0,"address":6442450944,"byte_length":16384,"protection":0,"protected_pages":4,"writable_pages":8,"rejected_result":1,"completion_rejections":1,"fs_base":140733193453096,{witness},{tickets},"pending_preserved":true,"resources_restored":true,"thread_mapping_preserved":true,"state_mapping_preserved":true,"nonexecutable":true,"guard_refused":true,"suffix_verified":true,"argument_count":3,"frame_projected":true}}"#
                    ));
                } else if seq == 14 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{altstack_reply}","level":"info","scenario":{scenario},"sequence":14,"result_bits":0,"descriptor_address":140733193447728,"descriptor_bytes":24,"address":6442467328,"byte_length":32768,"flags":0,"rejected_result":1,"completion_rejections":1,"fs_base":140733193453096,{witness},{tickets},"argument_count":2,"frame_projected":true,"pending_preserved":true,"guard_preserved":true,"descriptor_verified":true,"registered":true,"retired":true,"resources_restored":true}}"#
                    ));
                } else if seq == 15 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{stack_name_reply}","level":"info","scenario":{scenario},"sequence":15,"result_bits":0,"address":6442467328,"byte_length":32768,"name_address":1610648006,"name_bytes":20,"name_hex":"746872656164207369676e616c20737461636b00","rejected_result":1,"completion_rejections":1,"retired_sequence":{raw},"fs_base":140733193453096,{witness},{tickets},"argument_count":5,"frame_projected":true,"pending_preserved":true,"owner_verified":true,"name_revalidated":true,"name_retired":true,"guard_preserved":true,"registration_preserved":true,"state_name_preserved":true,"resources_restored":true}}"#
                    ));
                } else if seq == 16 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{relro_reply}","level":"info","scenario":{scenario},"sequence":16,"result_bits":0,"address":1612185600,"byte_length":40960,"protection":1,"protected_pages":10,"rejected_result":1,"completion_rejections":1,"retired_sequence":{raw},"fs_base":140733193453096,{witness},{tickets},"argument_count":3,"frame_projected":true,"pending_preserved":true,"owner_verified":true,"contents_preserved":true,"write_denied":true,"adjacent_writable":true,"names_preserved":true,"registration_preserved":true,"guard_preserved":true,"permissions_restored":true,"resources_restored":true}}"#
                    ));
                } else if seq == 17 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{bss_name_reply}","level":"info","scenario":{scenario},"sequence":17,"result_bits":0,"address":1612238848,"byte_length":114688,"name_address":1610667128,"name_bytes":5,"name_hex":"2e62737300","rejected_result":1,"completion_rejections":1,"retired_sequence":{raw},"fs_base":140733193453096,{witness},{tickets},"argument_count":5,"frame_projected":true,"pending_preserved":true,"owner_verified":true,"name_revalidated":true,"name_retired":true,"guard_preserved":true,"registration_preserved":true,"state_name_preserved":true,"stack_name_preserved":true,"relro_preserved":true,"initialized_page_excluded":true,"contents_preserved":true,"adjacent_writable":true,"resources_restored":true}}"#
                    ));
                } else if (18..=20).contains(&seq) {
                    let (protection, denied) = if seq == 19 { (3, false) } else { (1, true) };
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{globals_reply}","level":"info","scenario":{scenario},"sequence":{seq},"result_bits":0,"address":1612283904,"byte_length":16384,"protection":{protection},"affected_pages":4,"rejected_result":1,"completion_rejections":1,"retired_sequence":{raw},"fs_base":140733193453096,{witness},{tickets},"argument_count":3,"frame_projected":true,"pending_preserved":true,"owner_verified":true,"contents_preserved":true,"write_denied":{denied},"adjacent_writable":true,"names_preserved":true,"registration_preserved":true,"guard_preserved":true,"permissions_restored":true,"resources_restored":true,"relro_preserved":true}}"#
                    ));
                } else if matches!(seq, 21 | 22) {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{thread_reply}","level":"info","scenario":{scenario},"sequence":{seq},"result_bits":1,"rejected_result":2,"completion_rejections":1,"fs_base":140733193453096,{witness},{tickets},"argument_count":0,"frame_projected":true,"pending_preserved":true}}"#
                    ));
                } else if seq == 23 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{allocator_mapping_reply}","level":"info","scenario":{scenario},"sequence":23,"result_bits":7516192768,"byte_length":4096,"rounded_bytes":4096,"stage_token":23,"stage_attempts":3,"stage_rejections":2,"rejected_length":8192,"completion_rejections":1,"rejected_base":6442450944,"fs_base":140733193453096,"added_data_frames":1,"added_table_frames":4,"added_leases":2,"thread_mapping_base":4294967296,"state_mapping_base":5368709120,"stack_mapping_base":6442450944,{witness},{tickets},"zero_verified":true,"writable":true,"nonexecutable":true,"guard_refused":true,"thread_mapping_preserved":true,"state_mapping_preserved":true,"stack_mapping_preserved":true,"withdrawn":true,"resources_restored":true,"pending_preserved":true,"argument_count":6,"frame_projected":true}}"#
                    ));
                } else if seq == 24 {
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{allocator_name_reply}","level":"info","scenario":{scenario},"sequence":24,"result_bits":0,"address":7516192768,"byte_length":4096,"name_address":1610650630,"name_bytes":27,"name_hex":"62696f6e69635f616c6c6f635f736d616c6c5f6f626a6563747300","rejected_result":1,"completion_rejections":1,"retired_sequence":{raw},"fs_base":140733193453096,{witness},{tickets},"argument_count":5,"frame_projected":true,"pending_preserved":true,"owner_verified":true,"name_revalidated":true,"name_retired":true,"guard_preserved":true,"registration_preserved":true,"state_name_preserved":true,"stack_name_preserved":true,"bss_name_preserved":true,"relro_preserved":true,"globals_preserved":true,"resources_restored":true}}"#
                    ));
                } else {
                    let (rejected, refusals) = match seq {
                        2 => (1, 1),
                        3 => (0, 0),
                        6 => (5, 1),
                        _ => unreachable!(),
                    };
                    evidence.push(format!(
                        r#"{{"schema":1,"event":"{identity_reply}","level":"info","scenario":{scenario},"sequence":{seq},"result_bits":1,"rejected_token":{rejected},"completion_rejections":{refusals},"fs_base":140733193453096,{witness},{tickets},"pending_preserved":true,"stage_cleared":true}}"#
                    ));
                }
            }
            lines.extend(evidence);
            lines.push(format!(
                r#"{{"schema":1,"event":"{passed}","level":"info","scenario":{scenario},"raw_calls":{raw},"caller_returns":{returns},"native_calls":{calls},"last_committed_sequence":{returns},"retired_tasks":3,"data_pages":980,"table_frames":28,"leases":22,"peer_survived":true,"request_cleared":true,"source_cleared":true,"tls_cleared":true,"cpu_restored":true,"resources_restored":true}}"#,
            ));
        }
        (lines.join("\n"), plan, source)
    }

    fn verify(
        transcript: &str,
        plan: &[u64; plan_word_count],
        source: &[u8],
    ) -> Result<run_evidence, String> {
        let body = boot_source::replay.body(transcript, program_profile::android)?;
        observer::android.verify(&body, plan, source)
    }

    #[test]
    fn all_loader_guests_disable_network_and_only_android_requests_tcg_with_rdrand() {
        let args = |profile| {
            let mut command = Command::new("qemu-system-x86_64");
            configure_smoke_guest(&mut command, profile);
            command
                .get_args()
                .map(|arg| arg.to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            args(program_profile::android),
            ["-nic", "none", "-accel", "tcg", "-cpu", "Nehalem,+rdrand"]
        );
        for profile in [
            program_profile::true_program,
            program_profile::echo,
            program_profile::cat,
        ] {
            assert_eq!(args(profile), ["-nic", "none", "-cpu", "Nehalem"]);
        }
    }

    #[test]
    fn all_lifetimes_must_retire_in_order_with_no_extra_reply() {
        let (log, plan, source) = fixture();
        verify(&log, &plan, &source).unwrap();
        let lines = log.lines().collect::<Vec<_>>();
        assert_eq!(lines.len(), 572);
        for end in [
            12, 18, 28, 40, 54, 70, 88, 108, 130, 154, 180, 208, 238, 270, 304, 340, 378, 422, 470,
            520,
        ] {
            assert!(verify(&lines[..end].join("\n"), &plan, &source).is_err());
        }
        for index in 0..lines.len() {
            let mut changed = lines.clone();
            changed.remove(index);
            assert!(verify(&changed.join("\n"), &plan, &source).is_err());
            changed.insert(index, lines[index]);
            changed.insert(index, lines[index]);
            assert!(verify(&changed.join("\n"), &plan, &source).is_err());
            if index > 0 {
                let mut changed = lines.clone();
                changed.swap(index - 1, index);
                assert!(verify(&changed.join("\n"), &plan, &source).is_err());
            }
        }
        assert!(verify(&format!("{log}\n{}", lines[15]), &plan, &source).is_err());
    }

    #[test]
    fn current_boot_preserves_the_android_proof_and_counts_towards_the_limit() {
        let (old, plan, source) = fixture();
        let log = no_device_boot::with_absent_device_records(&old);
        assert_eq!(log.lines().count(), 578);
        let live = |raw: &str| {
            let body = boot_source::live.body(raw, program_profile::android)?;
            observer::android.verify(&body, &plan, &source)
        };
        live(&log).unwrap();
        assert!(live(&format!("{old}\n")).is_err());
        verify(&old, &plan, &source).unwrap();
        verify(&log, &plan, &source).unwrap();
        let over = format!(
            "{log}{}",
            "\n".repeat(android_transcript_limit + 1 - log.len())
        );
        assert!(verify(&over, &plan, &source).is_err());
        assert!(live(&over).is_err());
        let misplaced = log.replace(
            "kernel.network_device.clock",
            "kernel.network_device.expiry",
        );
        assert!(verify(&misplaced, &plan, &source).is_err());
        assert!(live(&misplaced).is_err());
    }

    #[test]
    fn all_twenty_one_launches_fit_the_transcript_and_record_limits() {
        let (log, plan, source) = fixture();
        let crlf = log.replace('\n', "\r\n");
        verify(&crlf, &plan, &source).unwrap();
        let full = format!("{log}{}", "\n".repeat(android_transcript_limit - log.len()));
        verify(&full, &plan, &source).unwrap();
        assert!(verify(&format!("{full}\n"), &plan, &source).is_err());

        let mapping = log
            .lines()
            .find(|line| line.contains(mapping_reply))
            .unwrap();
        let padded = format!("{mapping:4096}");
        verify(&log.replace(mapping, &padded), &plan, &source).unwrap();
        assert!(verify(&log.replace(mapping, &format!("{padded} ")), &plan, &source).is_err());
    }

    #[test]
    fn calls_tickets_peer_isolation_and_cleanup_are_bound_to_their_lifetime() {
        let (log, plan, source) = fixture();
        let lines = log.lines().collect::<Vec<_>>();
        // Each mutation affects exactly one lifetime. Replay every record
        // in that lifetime through the production parser and oracle. The
        // whole-log checks below also exercise the cross-launch invariants.
        let mut start = 8;
        for &(scenario, _, raw, native_calls) in launches {
            let run = lifetime {
                scenario,
                returns: raw - 1,
                native_calls,
            };
            let end = start + 2 * raw as usize + 2;
            let original = &lines[start..end];
            let mut baseline = original.iter().copied();
            verify_lifetime(&mut baseline, run, &plan, &source).unwrap();
            assert!(baseline.next().is_none());
            let rejects = |index: usize, old: &str, new: &str| {
                let mut variant = original.to_vec();
                let changed = variant[index].replace(old, new);
                assert_ne!(changed, variant[index], "fixture needs {old}");
                variant[index] = &changed;
                assert!(
                    verify_lifetime(&mut variant.into_iter(), run, &plan, &source).is_err(),
                    "scenario {scenario}, row {index}, {old}"
                );
            };
            for (index, line) in original.iter().enumerate() {
                for (key, value) in json_parser::new(line).parse_record().unwrap() {
                    let (old, new) = match value {
                        json_scalar::number(n) => {
                            let changed = n.parse::<u64>().unwrap() ^ 1;
                            (n, changed.to_string())
                        }
                        json_scalar::boolean(b) => (b.to_string(), (!b).to_string()),
                        json_scalar::string(_) if key.ends_with("_hex") => continue,
                        json_scalar::string(s) => (format!(r#""{s}""#), r#""other""#.into()),
                        json_scalar::null => panic!("unexpected null in {key}"),
                    };
                    rejects(
                        index,
                        &format!(r#""{key}":{old}"#),
                        &format!(r#""{key}":{new}"#),
                    );
                }
                rejects(index, r#""schema":1"#, r#""schema":1,"extra":0"#);
            }
            start = end;
        }
        assert_eq!(start, lines.len());
        let rejects = |index: usize, old: &str, new: &str| {
            let mut variant = lines.clone();
            let changed = variant[index].replace(old, new);
            assert_ne!(changed, variant[index], "fixture needs {old}");
            variant[index] = &changed;
            assert!(
                verify(&variant.join("\n"), &plan, &source).is_err(),
                "{index} {old}"
            );
        };
        // A different qualified CPU, stale ticket and no-op commit must
        // also be caught.
        rejects(12, "GenuineIntel", "AuthenticAMD");
        rejects(15, r#""rejected_token":2"#, r#""rejected_token":1"#);
        rejects(15, r#""frame_after_hex":"00"#, r#""frame_after_hex":"9e"#);
        rejects(67, r#""rejected_token":5"#, r#""rejected_token":4"#);
        rejects(66, r#""retired_sequence":7"#, r#""retired_sequence":6"#);
        // A successful zero return must replace faccessat's RAX, while
        // the held getrandom must retain its number even though both
        // boundaries report result_bits = 0.
        rejects(
            85,
            r#""frame_after_hex":"0000"#,
            r#""frame_after_hex":"0d01"#,
        );
        rejects(
            86,
            r#""frame_after_hex":"3e01"#,
            r#""frame_after_hex":"0000"#,
        );
    }

    #[test]
    fn matching_foreign_ids_and_replayed_ticket_pairs_are_rejected() {
        let (log, plan, source) = fixture();
        // Change all returned identifiers, including the registration
        // and every gettid. Agreement alone cannot establish identity.
        let wrong_id = log
            .replace(r#""result_bits":1,"#, r#""result_bits":7,"#)
            .replace(r#""word_before":1"#, r#""word_before":7"#)
            .replace(r#""word_at_commit":1"#, r#""word_at_commit":7"#)
            .replace(r#""word_at_retirement":1"#, r#""word_at_retirement":7"#)
            .replace(
                r#""frame_after_hex":"0100000000000000"#,
                r#""frame_after_hex":"0700000000000000"#,
            );
        assert_eq!(wrong_id.matches(r#""result_bits":7,"#).count(), 154);
        assert_eq!(wrong_id.matches(r#""frame_after_hex":"07"#).count(), 77);
        assert!(verify(&wrong_id, &plan, &source).is_err());

        // Both sides of the same transition must name the new incarnation,
        // even when the ticket numbers agree with the previous launch.
        let replay = log.replace(&words(&[3, 0, 3, 4]), &words(&[2, 0, 3, 4]));
        assert_eq!(replay.matches(&words(&[2, 0, 3, 4])).count(), 3);
        assert!(verify(&replay, &plan, &source).is_err());

        // Each adjacent return shares a ticket with its successor.
        // The last ticket in each incarnation names the held call only.
        for (incarnation, a, b, count) in [
            (4, 7, 8, 2),
            (4, 9, 10, 1),
            (5, 9, 10, 2),
            (5, 11, 12, 1),
            (6, 9, 10, 2),
            (6, 11, 12, 2),
            (6, 13, 14, 1),
            (7, 13, 14, 2),
            (7, 15, 16, 1),
            (8, 15, 16, 2),
            (8, 17, 18, 1),
            (9, 17, 18, 2),
            (9, 19, 20, 1),
            (10, 17, 18, 2),
            (10, 19, 20, 2),
            (10, 21, 22, 1),
            (11, 19, 20, 2),
            (11, 21, 22, 2),
            (11, 23, 24, 1),
            (12, 21, 22, 2),
            (12, 23, 24, 2),
            (12, 25, 26, 1),
            (13, 23, 24, 2),
            (13, 25, 26, 2),
            (13, 27, 28, 1),
            (14, 25, 26, 2),
            (14, 27, 28, 2),
            (14, 29, 30, 1),
            (15, 27, 28, 2),
            (15, 29, 30, 2),
            (15, 31, 32, 1),
            (16, 29, 30, 2),
            (16, 31, 32, 2),
            (16, 33, 34, 1),
            (17, 31, 32, 2),
            (17, 33, 34, 2),
            (17, 35, 36, 1),
            (18, 33, 34, 2),
            (18, 35, 36, 2),
            (18, 37, 38, 2),
            (18, 39, 40, 2),
            (18, 41, 42, 1),
            (19, 39, 40, 2),
            (19, 41, 42, 2),
            (19, 43, 44, 2),
            (19, 45, 46, 1),
            (20, 41, 42, 2),
            (20, 43, 44, 2),
            (20, 45, 46, 2),
            (20, 47, 48, 1),
            (21, 45, 46, 2),
            (21, 47, 48, 2),
            (21, 49, 50, 1),
        ] {
            let ticket = words(&[incarnation, 0, a, b]);
            assert_eq!(log.matches(&ticket).count(), count);
            let stale = log.replace(&ticket, &words(&[incarnation - 1, 0, a, b]));
            assert!(verify(&stale, &plan, &source).is_err());
        }
    }

    fn change_word(line: &mut String, field: &str, index: usize, old: u64, new: u64) {
        let prefix = format!(r#""{field}":""#);
        let offset = line.find(&prefix).unwrap() + prefix.len() + 16 * index;
        assert_eq!(&line[offset..offset + 16], words(&[old]));
        line.replace_range(offset..offset + 16, &words(&[new]));
    }

    #[test]
    fn changing_both_saved_copies_of_a_nonvolatile_register_is_rejected() {
        let (log, plan, source) = fixture();
        for line in log.lines().filter(|line| line.contains("frame_before_hex")) {
            let record = json_parser::new(line).parse_record().unwrap();
            let frame = reply_frame(&record, "frame_before_hex").unwrap();
            for index in [1, 4, 11, 12, 13, 14] {
                let mut changed = line.to_owned();
                let old = frame[index];
                for field in ["frame_before_hex", "frame_after_hex"] {
                    change_word(&mut changed, field, index, old, old ^ 8);
                }
                assert!(verify(&log.replace(line, &changed), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn tid_registration_requires_the_exact_original_word() {
        let (log, plan, source) = fixture();
        // Even a matching packet and frame pair cannot select a different
        // aligned word in the same region or the new temporary TLS mapping.
        for (boundary_index, reply_index) in call_rows(5).skip(1) {
            for address in [0x6019_d09c, 0x1_0000_0000] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                for index in [boundary_index, reply_index] {
                    assert!(lines[index].contains("1612304536"));
                    lines[index] = lines[index].replace("1612304536", &address.to_string());
                }
                let reply = &mut lines[reply_index];
                for (field, word) in [
                    ("request_hex", 3),
                    ("frame_before_hex", 6),
                    ("frame_after_hex", 6),
                ] {
                    change_word(reply, field, word, 0x6019_d098, address);
                }
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn a_consistently_relocated_tls_mapping_is_rejected() {
        let (log, plan, source) = fixture();
        // Move every pointer by 4 GiB. The raw mmap result, both readbacks
        // and the successor's RSI all agree, including the wire evidence.
        let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
        for index in [32, 33, 37] {
            lines[index] = lines[index]
                .replace("4294967296", "8589934592")
                .replace("4294971392", "8589938688");
        }
        assert_eq!(lines[32..=37].join("\n").matches("8589934592").count(), 5);
        for (line, field, word) in [
            (37, "frame_after_hex", 0),
            (38, "request_hex", 4),
            (38, "frame_before_hex", 5),
            (38, "frame_after_hex", 5),
        ] {
            change_word(&mut lines[line], field, word, 0x1_0000_0000, 0x2_0000_0000);
        }
        assert!(verify(&lines.join("\n"), &plan, &source).is_err());
    }

    #[test]
    fn second_mapping_must_be_distinct_and_keep_the_unrounded_request_size() {
        let (log, plan, source) = fixture();
        // Rewrite both the mmap return and the subsequent prctl packet,
        // including the duplicate mapping base carried in R14.
        let mut alias = log.lines().map(str::to_owned).collect::<Vec<_>>();
        for index in [117, 118, 127] {
            assert!(alias[index].contains("5368709120"));
            alias[index] = alias[index].replace("5368709120", "4294967296");
        }
        for (index, field, word) in [
            (127, "frame_after_hex", 0),
            (128, "request_hex", 5),
            (128, "frame_before_hex", 3),
            (128, "frame_after_hex", 3),
            (128, "frame_before_hex", 13),
            (128, "frame_after_hex", 13),
        ] {
            change_word(&mut alias[index], field, word, 5368709120, 4294967296);
        }
        assert!(verify(&alias.join("\n"), &plan, &source).is_err());

        // The page size is only the backing size. Both caller frames
        // and both invocations must keep the original 1104-byte length.
        let mut rounded = log.lines().map(str::to_owned).collect::<Vec<_>>();
        for index in [117, 118, 127] {
            assert!(rounded[index].contains(":1104,"));
            rounded[index] = rounded[index].replace(":1104,", ":4096,");
        }
        for (index, argument, register) in [(127, 4, 5), (128, 6, 9)] {
            change_word(&mut rounded[index], "request_hex", argument, 1104, 4096);
            for field in ["frame_before_hex", "frame_after_hex"] {
                change_word(&mut rounded[index], field, register, 1104, 4096);
            }
        }
        assert!(verify(&rounded.join("\n"), &plan, &source).is_err());
    }

    #[test]
    fn prctl_requires_the_exact_label_from_the_pinned_read_only_image() {
        let (log, plan, source) = fixture();
        for offset in 338..354 {
            let mut changed = source.clone();
            changed[offset] ^= 1;
            let mut altered = plan;
            altered[3] = linux_loader_entry_artifact::fnv64(&changed);
            let updated = log
                .replace(&plan[3].to_string(), &altered[3].to_string())
                .replace(
                    "6172633472616e646f6d206461746100",
                    &hex(changed[338..354].iter().copied()),
                );
            assert!(
                verify(&updated, &altered, &changed).is_err(),
                "label byte {offset}"
            );
        }
        // Reject a writable or executable label, or an uninitialized NUL.
        for (index, value) in [(21, 3), (21, 5), (48, 15)] {
            let mut altered = plan;
            altered[index] = value;
            assert!(verify(&log, &altered, &source).is_err());
        }
    }

    #[test]
    fn prctl_receipt_must_bind_the_original_owner_and_exact_byte_count() {
        let (log, plan, source) = fixture();
        let lines = log.lines().collect::<Vec<_>>();
        // Keep the receipt, wire packet, caller frame pair and raw call in
        // agreement. None may silently substitute TLS, a page or a suffix.
        for (key, arg, register, old, new) in [
            ("address", 2, 3, 5368709120, 4294967296),
            ("byte_length", 3, 9, 1104, 4096),
            ("name_address", 4, 7, 1610618761, 1610618762),
        ] {
            let mut changed = lines.clone();
            let call = lines[140].replace(
                &format!(r#""arg{arg}":{old}"#),
                &format!(r#""arg{arg}":{new}"#),
            );
            let mut reply =
                lines[151].replace(&format!(r#""{key}":{old}"#), &format!(r#""{key}":{new}"#));
            assert_ne!(lines[140], call);
            assert_ne!(lines[151], reply);
            change_word(&mut reply, "request_hex", 3 + arg, old, new);
            for field in ["frame_before_hex", "frame_after_hex"] {
                change_word(&mut reply, field, register, old, new);
                if key == "address" {
                    change_word(&mut reply, field, 13, old, new);
                }
            }
            changed[140] = &call;
            changed[151] = &reply;
            assert!(
                verify(&changed.join("\n"), &plan, &source).is_err(),
                "{key}"
            );
        }
    }

    #[test]
    fn naming_request_is_held_then_returns_zero_in_later_launches() {
        let (log, plan, source) = fixture();
        let lines = log.lines().collect::<Vec<_>>();
        // Identical prctl packets have different results in RAX. Neither
        // the held frame nor the successful reply is interchangeable.
        for (index, old, new) in wrong_rax(10, 157) {
            let mut altered = lines[index].to_owned();
            change_word(&mut altered, "frame_after_hex", 0, old, new);
            assert!(verify(&log.replace(lines[index], &altered), &plan, &source).is_err());
        }
        let label = "6172633472616e646f6d206461746100";
        assert_eq!(log.matches(label).count(), 12);
        for bad in [label[..30].to_owned(), format!("{label}00")] {
            assert!(verify(&log.replace(label, &bad), &plan, &source).is_err());
        }
    }

    #[test]
    fn held_and_committed_calls_require_exact_projections() {
        let (log, plan, source) = fixture();
        let lines = log.lines().collect::<Vec<_>>();
        // Check both the held calls and their replies in later launches.
        for (sequence, count) in (11..=25).zip([1, 6, 3, 2, 5, 3, 5, 3, 3, 3, 0, 0, 6, 5, 6]) {
            for (_, index) in call_rows(sequence) {
                let projection = format!(r#","argument_count":{count},"frame_projected":true"#);
                assert!(lines[index].contains(&projection));
                for bad in [
                    "",
                    r#","argument_count":1"#,
                    r#","frame_projected":true"#,
                    r#","argument_count":1,"frame_projected":false"#,
                ] {
                    let modified = lines[index].replace(&projection, bad);
                    assert!(verify(&log.replace(lines[index], &modified), &plan, &source).is_err());
                }
            }
        }
    }

    // Change the syscall, packet and both projected frames in agreement.
    fn change_argument(
        lines: &mut [String],
        call: usize,
        evidence: usize,
        arg: usize,
        old: u64,
        new: u64,
    ) {
        let register = [6, 5, 3, 9, 7, 8][arg];
        let key = format!(r#""arg{arg}":{old}"#);
        assert!(lines[call].contains(&key));
        lines[call] = lines[call].replace(&key, &format!(r#""arg{arg}":{new}"#));
        change_word(&mut lines[evidence], "request_hex", 3 + arg, old, new);
        for field in ["frame_before_hex", "frame_after_hex"] {
            change_word(&mut lines[evidence], field, register, old, new);
        }
    }

    #[test]
    fn only_the_calling_thread_can_receive_the_ordinary_policy() {
        let (log, plan, source) = fixture();
        // Keep the wire packet, both saved frames and the syscall boundary
        // consistent. Reject a different pid or any published scratch word.
        for (call, evidence) in call_rows(11) {
            for arg in 0..6 {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                change_argument(&mut lines, call, evidence, arg, 0, 1);
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
        // A matching result in the boundary, reply and RAX still cannot
        // substitute a different scheduling policy or replay the query.
        for result in [1, 145] {
            let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
            for index in [165, 177] {
                assert!(lines[index].contains(r#""result_bits":0"#));
                lines[index] = lines[index]
                    .replace(r#""result_bits":0"#, &format!(r#""result_bits":{result}"#));
            }
            change_word(&mut lines[177], "frame_after_hex", 0, 0, result);
            assert!(verify(&lines.join("\n"), &plan, &source).is_err());
        }
    }

    #[test]
    fn scheduling_successor_must_request_the_exact_mapping() {
        let (log, plan, source) = fixture();
        // The four mmap calls share one syscall site. Do not confuse
        // their sizes, discard the fd or accept its sign-extended form.
        for (call, evidence) in call_rows(12) {
            for (arg, old, new) in [
                (0, 0, 0x1_0000_0000),
                (1, 49152, 12288),
                (1, 49152, 1104),
                (2, 3, 7),
                (3, 34, 2),
                (4, 4294967295, 0),
                (4, 4294967295, u64::MAX),
                (5, 0, 4096),
            ] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                change_argument(&mut lines, call, evidence, arg, old, new);
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn stack_mapping_cannot_alias_or_relocate_even_if_protection_tracks_it() {
        let (log, plan, source) = fixture();
        for (call, reply) in call_rows(12).skip(1) {
            for base in [0x1_0000_0000, 0x1_4000_0000, 0x1_8000_1000] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                for index in [call, reply] {
                    let key = r#""result_bits":6442450944"#;
                    assert!(lines[index].contains(key));
                    lines[index] = lines[index].replace(key, &format!(r#""result_bits":{base}"#));
                }
                change_word(&mut lines[reply], "frame_after_hex", 0, 6442450944, base);
                change_argument(&mut lines, call + 1, reply + 1, 0, 6442450944, base);
                if lines[reply + 1].contains(stack_guard_reply) {
                    lines[reply + 1] = lines[reply + 1]
                        .replace(r#""address":6442450944"#, &format!(r#""address":{base}"#));
                }
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn held_and_committed_protection_cover_only_the_prefix_and_omit_scratch_words() {
        let (log, plan, source) = fixture();
        for (call, evidence) in call_rows(13) {
            for (arg, old, new) in [
                (0, 6442450944, 6442450944 + 16384),
                (1, 16384, 4096),
                (1, 16384, 49152),
                (2, 0, 3),
                (3, 0, 34),
                (4, 0, 0xffff_ffff),
                (5, 0, 1),
            ] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                change_argument(&mut lines, call, evidence, arg, old, new);
                // Keep the receipt in step with the boundary, wire request
                // and both frames. A consistent change must still fail.
                if lines[evidence].contains(stack_guard_reply) && arg < 3 {
                    let key = ["address", "byte_length", "protection"][arg];
                    let old_field = format!(r#""{key}":{old}"#);
                    assert!(lines[evidence].contains(&old_field));
                    lines[evidence] =
                        lines[evidence].replace(&old_field, &format!(r#""{key}":{new}"#));
                }
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn protection_returns_zero_only_after_the_held_launch() {
        let (log, plan, source) = fixture();
        // Both boundaries publish zero result bits. Only an accepted
        // mprotect may replace syscall 10 with zero in the saved RAX.
        for (index, old, new) in wrong_rax(13, 10) {
            let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
            change_word(&mut lines[index], "frame_after_hex", 0, old, new);
            assert!(verify(&lines.join("\n"), &plan, &source).is_err());
        }
        // Replaying the refused result as a successful completion is
        // invalid even when every copy of that result agrees.
        let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
        for index in [221, 235] {
            assert!(lines[index].contains(r#""result_bits":0"#));
            lines[index] = lines[index].replace(r#""result_bits":0"#, r#""result_bits":1"#);
        }
        change_word(&mut lines[235], "frame_after_hex", 0, 0, 1);
        assert!(verify(&lines.join("\n"), &plan, &source).is_err());
    }

    #[test]
    fn alternate_stack_uses_only_a_descriptor_and_a_null_old_stack_pointer() {
        let (log, plan, source) = fixture();
        // Both the held call and its later completion must identify the
        // descriptor on the caller stack, even if every public copy agrees.
        for (call, evidence) in call_rows(14) {
            for (arg, old, new) in [
                (0, 0x7fff_0000_e930, 0x7fff_0000_e938),
                (0, 0x7fff_0000_e930, 0x1_8000_4000),
                (1, 0, 0x7fff_0000_e930),
                (2, 0, 1),
                (3, 0, 1),
                (4, 0, 1),
                (5, 0, 1),
            ] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                change_argument(&mut lines, call, evidence, arg, old, new);
                if arg == 0 && lines[evidence].contains(altstack_reply) {
                    lines[evidence] = lines[evidence].replace(
                        r#""descriptor_address":140733193447728"#,
                        &format!(r#""descriptor_address":{new}"#),
                    );
                }
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn sigaltstack_preserves_the_held_frame_then_returns_zero() {
        let (log, plan, source) = fixture();
        for (index, old, new) in wrong_rax(14, 131) {
            let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
            change_word(&mut lines[index], "frame_after_hex", 0, old, new);
            assert!(verify(&lines.join("\n"), &plan, &source).is_err());
        }
        let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
        for index in [252, 267] {
            assert!(lines[index].contains(r#""result_bits":0"#));
            lines[index] = lines[index].replace(r#""result_bits":0"#, r#""result_bits":1"#);
        }
        change_word(&mut lines[267], "frame_after_hex", 0, 0, 1);
        assert!(verify(&lines.join("\n"), &plan, &source).is_err());

        // The receipt reports the checked fields, never raw caller bytes.
        for extra in ["descriptor_hex", "padding_hex"] {
            let changed = log.replace(
                r#""descriptor_verified":true"#,
                &format!(r#""descriptor_verified":true,"{extra}":"00""#),
            );
            assert!(verify(&changed, &plan, &source).is_err());
        }
    }

    #[test]
    fn successor_can_name_only_the_registered_suffix_and_omits_scratch() {
        let (log, plan, source) = fixture();
        // Keep the registration, naming receipt, wire request, boundary
        // and both projected frames consistent for both prctl outcomes.
        for (call, evidence) in call_rows(15) {
            for (arg, old, new) in [
                (0, 0x5356_4d41, 0),
                (1, 0, 1),
                (2, 6442467328, 6442450944),
                (2, 6442467328, 5368709120),
                (2, 6442467328, 6442467328 + 4096),
                (3, 32768, 49152),
                (3, 32768, 32767),
                (4, 0x6000_89c6, 0x6000_1789),
                (5, 0, 1),
            ] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                change_argument(&mut lines, call, evidence, arg, old, new);
                if (2..=4).contains(&arg) {
                    let key = ["address", "byte_length", "name_address"][arg - 2];
                    let prior = format!(r#""{key}":{old}"#);
                    let new_field = format!(r#""{key}":{new}"#);
                    if arg < 4 {
                        assert!(lines[evidence - 1].contains(&prior));
                        lines[evidence - 1] = lines[evidence - 1].replace(&prior, &new_field);
                    }
                    if lines[evidence].contains(stack_name_reply) {
                        assert!(lines[evidence].contains(&prior));
                        lines[evidence] = lines[evidence].replace(&prior, &new_field);
                    }
                }
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn stack_naming_preserves_the_held_frame_then_returns_zero() {
        let (log, plan, source) = fixture();
        for (index, old, new) in wrong_rax(15, 157) {
            let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
            change_word(&mut lines[index], "frame_after_hex", 0, old, new);
            assert!(verify(&lines.join("\n"), &plan, &source).is_err());
        }

        // A rejected completion must never be published as a return.
        let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
        for index in [285, 301] {
            assert!(lines[index].contains(r#""result_bits":0"#));
            lines[index] = lines[index].replace(r#""result_bits":0"#, r#""result_bits":1"#);
        }
        change_word(&mut lines[301], "frame_after_hex", 0, 0, 1);
        assert!(verify(&lines.join("\n"), &plan, &source).is_err());
    }

    #[test]
    fn held_and_committed_mprotect_require_exact_relro_pages_and_prot_read() {
        let (log, plan, source) = fixture();
        for (call, evidence) in call_rows(16) {
            for (arg, old, new) in [
                (0, 0x6018_0000, 0x6018_1000),
                (0, 0x6018_0000, 0x1_8000_0000),
                (1, 40960, 0x97b8), // file bytes omit the last part of the mapping
                (1, 40960, 45056),
                (2, 1, 0),
                (2, 1, 3),
                (3, 0, 1),
                (4, 0, 1),
                (5, 0, 1),
            ] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                change_argument(&mut lines, call, evidence, arg, old, new);
                if lines[evidence].contains(relro_reply) && arg < 3 {
                    let key = ["address", "byte_length", "protection"][arg];
                    let prior = format!(r#""{key}":{old}"#);
                    assert!(lines[evidence].contains(&prior));
                    lines[evidence] = lines[evidence].replace(&prior, &format!(r#""{key}":{new}"#));
                }
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn both_data_segments_require_their_original_mapping_and_initialized_extent() {
        let (log, plan, source) = fixture();
        for (index, value) in [
            (34, 0x6018_1000),
            (35, 9),
            (35, 11),
            (36, 1),
            (36, 7),
            (37, 0x6018_d000),
            (38, 28),
            (38, 30),
            (39, 1),
            (39, 7),
            (61, 0x6018_1000),
            (62, u64::MAX),
            (63, 0xa000),
            (64, 0x6018_d000),
            (65, plan[2] - 4095),
            (66, 4095),
            (66, 4097),
        ] {
            let mut altered = plan;
            altered[index] = value;
            assert!(
                verify(&log, &altered, &source).is_err(),
                "plan[{index}]={value}"
            );
        }
        for alias in [
            [0x6018_9000, 1, 3],
            [0x6017_f000, 2, 1],
            [0x6018_0000, 10, 3],
            [0x6018_d000, 28, 3],
            [0x601a_8000, 1, 1],
            [u64::MAX - 4095, 1, 3],
            [0, u64::MAX, 3],
        ] {
            let mut altered = plan;
            altered[28..31].copy_from_slice(&alias);
            assert!(verify(&log, &altered, &source).is_err());
        }
        // Even one byte initialized by a second source invalidates
        // ownership or the interpretation as a zero-fill suffix.
        for address in [
            0x6018_0000,
            0x6018_9fff,
            0x6018_c000,
            0x6018_d000,
            0x601a_8fff,
        ] {
            let mut altered = plan;
            altered[67..70].copy_from_slice(&[address, 0, 1]);
            assert!(verify(&log, &altered, &source).is_err());
        }
    }

    #[test]
    fn relro_returns_zero_only_after_its_held_launch() {
        let (log, plan, source) = fixture();
        for (index, old, new) in wrong_rax(16, 10) {
            let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
            change_word(&mut lines[index], "frame_after_hex", 0, old, new);
            assert!(verify(&lines.join("\n"), &plan, &source).is_err());
        }
        let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
        for index in [320, 337] {
            assert!(lines[index].contains(r#""result_bits":0"#));
            lines[index] = lines[index].replace(r#""result_bits":0"#, r#""result_bits":1"#);
        }
        change_word(&mut lines[337], "frame_after_hex", 0, 0, 1);
        assert!(verify(&lines.join("\n"), &plan, &source).is_err());

        // The witness may attest to contents, never expose their bytes.
        for extra in ["page_hex", "before_hex", "after_hex"] {
            let changed = log.replace(
                r#""contents_preserved":true"#,
                &format!(r#""contents_preserved":true,"{extra}":"00""#),
            );
            assert!(verify(&changed, &plan, &source).is_err());
        }
    }

    #[test]
    fn held_and_committed_bss_name_bind_the_exact_zero_fill_suffix() {
        let (log, plan, source) = fixture();
        for (call, evidence) in call_rows(17) {
            for (arg, old, new) in [
                (0, 0x5356_4d41, 0),
                (1, 0, 1),
                (2, 0x6018_d000, 0x6018_c000),
                (2, 0x6018_d000, 0x6018_0000),
                (2, 0x6018_d000, 0x6019_8000),
                (3, 114688, 118784),
                (3, 114688, 114687),
                (4, 0x6000_d478, 0x6000_89c6),
                (5, 0, 1),
            ] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                change_argument(&mut lines, call, evidence, arg, old, new);
                if lines[evidence].contains(bss_name_reply) && (2..=4).contains(&arg) {
                    let key = ["address", "byte_length", "name_address"][arg - 2];
                    let field = format!(r#""{key}":{old}"#);
                    assert!(lines[evidence].contains(&field));
                    lines[evidence] = lines[evidence].replace(&field, &format!(r#""{key}":{new}"#));
                }
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn bss_reply_requires_the_initialized_read_only_label_including_nul() {
        let (log, plan, source) = fixture();
        let label = "2e62737300";
        assert_eq!(log.matches(label).count(), 5);
        for bad in [&label[..8], "2e6273730000", "2e62737301"] {
            assert!(verify(&log.replace(label, bad), &plan, &source).is_err());
        }
        for offset in 391..396 {
            let mut changed = source.clone();
            changed[offset] ^= 1;
            let mut altered = plan;
            altered[3] = linux_loader_entry_artifact::fnv64(&changed);
            let updated = log
                .replace(&plan[3].to_string(), &altered[3].to_string())
                .replace(label, &hex(changed[391..396].iter().copied()));
            assert!(
                verify(&updated, &altered, &changed).is_err(),
                "label byte {offset}"
            );
        }
        for (index, value) in [(27, 3), (27, 5), (60, 4)] {
            let mut altered = plan;
            altered[index] = value;
            assert!(verify(&log, &altered, &source).is_err());
        }
    }

    #[test]
    fn bss_naming_returns_zero_only_after_the_held_launch() {
        let (log, plan, source) = fixture();
        for (index, old, new) in wrong_rax(17, 157).chain(wrong_rax(18, 10)) {
            let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
            change_word(&mut lines[index], "frame_after_hex", 0, old, new);
            assert!(verify(&lines.join("\n"), &plan, &source).is_err());
        }
        let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
        for index in [357, 375] {
            assert!(lines[index].contains(r#""result_bits":0"#));
            lines[index] = lines[index].replace(r#""result_bits":0"#, r#""result_bits":1"#);
        }
        change_word(&mut lines[375], "frame_after_hex", 0, 0, 1);
        assert!(verify(&lines.join("\n"), &plan, &source).is_err());
    }

    #[test]
    fn globals_permissions_cycle_only_on_the_same_four_interior_pages() {
        let (log, plan, source) = fixture();
        // Keep the syscall, packet, both frames and repeated receipt fields
        // consistent. Moving into RELRO or onto the thread word must fail.
        for (sequence, protection) in [(18, 1), (19, 3), (20, 1)] {
            for (call, evidence) in call_rows(sequence) {
                for (arg, old, new) in [
                    (0, 0x6019_8000, 0x6018_0000),
                    (0, 0x6019_8000, 0x6018_d000),
                    (0, 0x6019_8000, 0x6019_a000),
                    (0, 0x6019_8000, 0x6019_8001),
                    (1, 16384, 24576),
                    (1, 16384, 16383),
                    (2, protection, 0),
                    (2, protection, protection ^ 2),
                    (2, protection, protection | 4),
                    (3, 0, 1),
                    (4, 0, 1),
                    (5, 0, 1),
                ] {
                    let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                    change_argument(&mut lines, call, evidence, arg, old, new);
                    if lines[evidence].contains(globals_reply) && arg < 3 {
                        let key = ["address", "byte_length", "protection"][arg];
                        let field = format!(r#""{key}":{old}"#);
                        assert!(lines[evidence].contains(&field));
                        lines[evidence] =
                            lines[evidence].replace(&field, &format!(r#""{key}":{new}"#));
                        if arg == 2 && new == (protection ^ 2) {
                            lines[evidence] = lines[evidence].replace(
                                &format!(r#""write_denied":{}"#, protection == 1),
                                &format!(r#""write_denied":{}"#, new == 1),
                            );
                        }
                    }
                    assert!(verify(&lines.join("\n"), &plan, &source).is_err());
                }
            }
        }
    }

    #[test]
    fn every_live_receipt_tracks_the_last_call_across_multi_reply_launches() {
        let (log, plan, source) = fixture();
        // TID registration, three names, RELRO and all three globals replies.
        // Only the last launch also commits the fourth name.
        for (terminal, early, count) in [(21, 19, 8), (23, 21, 8), (24, 23, 8), (25, 24, 9)] {
            let key = format!(r#""retired_sequence":{terminal}"#);
            assert_eq!(log.matches(&key).count(), count);
            // Agreement across all receipts cannot justify an earlier
            // retirement, even at the previous launch's held call.
            let stale = log.replace(&key, &format!(r#""retired_sequence":{early}"#));
            assert!(verify(&stale, &plan, &source).is_err());
        }
    }

    #[test]
    fn globals_replies_must_return_zero_before_the_first_thread_query() {
        let (log, plan, source) = fixture();
        for (call, reply) in (18..=20).flat_map(call_rows) {
            let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
            if !lines[reply].contains(globals_reply) {
                continue;
            }
            for index in [call, reply] {
                assert!(lines[index].contains(r#""result_bits":0"#));
                lines[index] = lines[index].replace(r#""result_bits":0"#, r#""result_bits":1"#);
            }
            change_word(&mut lines[reply], "frame_after_hex", 0, 0, 1);
            assert!(verify(&lines.join("\n"), &plan, &source).is_err());
        }
    }

    #[test]
    fn thread_queries_require_zero_arguments_and_the_registered_id_on_distinct_frames() {
        let (log, plan, source) = fixture();
        let original = log.lines().map(str::to_owned).collect::<Vec<_>>();
        for (call, reply) in call_rows(21).chain(call_rows(22)) {
            for arg in 0..6 {
                let mut lines = original.clone();
                change_argument(&mut lines, call, reply, arg, 0, 1);
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
            if original[reply].contains(held) {
                for value in [0, 1] {
                    let mut lines = original.clone();
                    change_word(&mut lines[reply], "frame_after_hex", 0, 186, value);
                    assert!(verify(&lines.join("\n"), &plan, &source).is_err());
                }
                continue;
            }
            // Change the result consistently in the boundary, receipt and
            // resumed RAX. Even the explicitly refused ID must fail.
            for result in [0, 2, 186] {
                let mut lines = original.clone();
                for index in [call, reply] {
                    assert!(lines[index].contains(r#""result_bits":1"#));
                    lines[index] = lines[index]
                        .replace(r#""result_bits":1"#, &format!(r#""result_bits":{result}"#));
                }
                change_word(&mut lines[reply], "frame_after_hex", 0, 1, result);
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
            // Both invocations use the same stub but have different stacks.
            let (sp, other) = if original[call].contains(r#""sequence":21,"#) {
                (0x7fff_0000_e898, 0x7fff_0000_e838)
            } else {
                (0x7fff_0000_e838, 0x7fff_0000_e898)
            };
            let mut lines = original.clone();
            let key = format!(r#""stack_pointer":{sp}"#);
            assert!(lines[call].contains(&key));
            lines[call] = lines[call].replace(&key, &format!(r#""stack_pointer":{other}"#));
            for field in ["frame_before_hex", "frame_after_hex"] {
                change_word(&mut lines[reply], field, 20, sp, other);
            }
            assert!(verify(&lines.join("\n"), &plan, &source).is_err());
        }
    }

    #[test]
    fn both_held_and_committed_allocator_requests_require_the_exact_one_page_mmap() {
        let (log, plan, source) = fixture();
        for (call, evidence) in call_rows(23).chain(call_rows(25)) {
            for (arg, old, new) in [
                (0, 0, 0x1_8000_0000),
                (1, 4096, 1104),
                (1, 4096, 8192),
                (1, 4096, 12288),
                (1, 4096, 49152),
                (2, 3, 7),
                (3, 34, 2),
                (4, 4294967295, u64::MAX),
                (5, 0, 4096),
            ] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                change_argument(&mut lines, call, evidence, arg, old, new);
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
            let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
            let rax = if lines[evidence].contains(held) {
                9
            } else {
                7516192768
            };
            change_word(&mut lines[evidence], "frame_after_hex", 0, rax, 0);
            assert!(verify(&lines.join("\n"), &plan, &source).is_err());
        }
    }

    #[test]
    fn repeated_mmap_cannot_reuse_the_first_request_or_its_result() {
        let (log, plan, source) = fixture();
        let lines = log.lines().collect::<Vec<_>>();
        let (call, pending) = call_rows(25).next().unwrap();
        // The six arguments, saved registers and trap site are identical.
        // Change the sequence in all three places and retain the saved RAX.
        let mut stale = lines.clone();
        let key = r#""sequence":25"#;
        let replacement = r#""sequence":23"#;
        let stale_call = lines[call].replace(key, replacement);
        let mut request = lines[pending].replace(key, replacement);
        assert_ne!(stale_call, lines[call]);
        assert_ne!(request, lines[pending]);
        change_word(&mut request, "request_hex", 1, 25, 23);
        stale[call] = &stale_call;
        stale[pending] = &request;
        assert!(verify(&stale.join("\n"), &plan, &source).is_err());

        let mut returned = lines[pending].to_owned();
        change_word(&mut returned, "frame_after_hex", 0, 9, 7516192768);
        assert!(verify(&log.replace(lines[pending], &returned), &plan, &source).is_err());
    }

    #[test]
    fn allocator_page_cannot_alias_or_relocate_even_if_the_name_tracks_it() {
        let (log, plan, source) = fixture();
        for (call, reply) in call_rows(23).skip(1) {
            for base in [
                mapping_base,
                state_base,
                stack_mapping_base,
                allocator_base + 4096,
            ] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                for index in [call, reply] {
                    let key = r#""result_bits":7516192768"#;
                    assert!(lines[index].contains(key));
                    lines[index] = lines[index].replace(key, &format!(r#""result_bits":{base}"#));
                }
                change_word(&mut lines[reply], "frame_after_hex", 0, 7516192768, base);
                change_argument(&mut lines, call + 1, reply + 1, 2, 7516192768, base);
                if lines[reply + 1].contains(allocator_name_reply) {
                    let key = r#""address":7516192768"#;
                    assert!(lines[reply + 1].contains(key));
                    lines[reply + 1] =
                        lines[reply + 1].replace(key, &format!(r#""address":{base}"#));
                }
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn held_and_committed_allocator_names_require_the_exact_page_and_projected_arguments() {
        let (log, plan, source) = fixture();
        for (call, evidence) in call_rows(24) {
            for (arg, old, new) in [
                (0, 0x5356_4d41, 0),
                (1, 0, 1),
                (2, 7516192768, 6442450944),
                (3, 4096, 4095),
                (3, 4096, 8192),
                (4, 0x6000_9406, 0x6000_89c6),
                (5, 0, 1),
            ] {
                let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
                change_argument(&mut lines, call, evidence, arg, old, new);
                if lines[evidence].contains(allocator_name_reply) && (2..=4).contains(&arg) {
                    let key = ["address", "byte_length", "name_address"][arg - 2];
                    let field = format!(r#""{key}":{old}"#);
                    assert!(lines[evidence].contains(&field));
                    lines[evidence] = lines[evidence].replace(&field, &format!(r#""{key}":{new}"#));
                }
                assert!(verify(&lines.join("\n"), &plan, &source).is_err());
            }
        }
    }

    #[test]
    fn allocator_name_has_a_single_zero_return_after_an_unchanged_held_request() {
        let (log, plan, source) = fixture();
        let lines = log.lines().collect::<Vec<_>>();
        for (index, old, new) in wrong_rax(24, 157) {
            let mut altered = lines[index].to_owned();
            change_word(&mut altered, "frame_after_hex", 0, old, new);
            assert!(verify(&log.replace(lines[index], &altered), &plan, &source).is_err());
        }
        // Agreement on the refused result in the boundary, receipt and RAX
        // cannot turn the first proposal into a successful completion.
        let (call, reply) = call_rows(24).nth(1).unwrap();
        let mut altered = lines.into_iter().map(str::to_owned).collect::<Vec<_>>();
        for index in [call, reply] {
            assert!(altered[index].contains(r#""result_bits":0"#));
            altered[index] = altered[index].replace(r#""result_bits":0"#, r#""result_bits":1"#);
        }
        change_word(&mut altered[reply], "frame_after_hex", 0, 0, 1);
        assert!(verify(&altered.join("\n"), &plan, &source).is_err());
    }

    #[test]
    fn allocator_name_including_nul_must_come_from_read_only_initialized_bytes() {
        let (log, plan, source) = fixture();
        let label = "62696f6e69635f616c6c6f635f736d616c6c5f6f626a6563747300";
        assert_eq!(log.matches(label).count(), 1);
        for bad in [&label[..52], &format!("{label}00"), "2e62737300"] {
            assert!(verify(&log.replace(label, bad), &plan, &source).is_err());
        }
        // Bind both the held and committed names to the original bytes,
        // even when the modified image hash and receipt agree.
        // Check the last launch separately so rejection of the earlier held
        // name cannot mask a missing check in the committed receipt.
        let (call, _) = call_rows(24).nth(1).unwrap();
        let committed = |text: &str, plan: &[u64; plan_word_count], source: &[u8]| {
            let (scenario, _, raw, native_calls) = launches[20];
            let run = lifetime {
                scenario,
                returns: raw - 1,
                native_calls,
            };
            verify_lifetime(&mut text.lines().skip(call - 24), run, plan, source)
        };
        committed(&log, &plan, &source).unwrap();
        let start = plan[68] as usize;
        for offset in 0..27 {
            let mut image = source.clone();
            image[start + offset] ^= 1;
            let mut altered = plan;
            altered[3] = linux_loader_entry_artifact::fnv64(&image);
            let updated = log
                .replace(&plan[3].to_string(), &altered[3].to_string())
                .replace(label, &hex(image[start..start + 27].iter().copied()));
            assert!(verify(&updated, &altered, &image).is_err(), "byte {offset}");
            assert!(
                committed(&updated, &altered, &image).is_err(),
                "byte {offset}"
            );
        }
        for (index, value) in [(29, 0), (30, 3), (30, 5), (69, 26)] {
            let mut altered = plan;
            altered[index] = value;
            assert!(
                verify(&log, &altered, &source).is_err()
                    && committed(&log, &altered, &source).is_err(),
                "plan[{index}]={value}"
            );
        }
    }

    #[test]
    fn signal_stack_name_requires_one_initialized_read_only_label_including_nul() {
        let (log, plan, source) = fixture();
        let label = "746872656164207369676e616c20737461636b00";
        assert_eq!(log.matches(label).count(), 7);
        for bad in [
            &label[..38],
            &format!("{label}00"),
            "6172633472616e646f6d206461746100",
        ] {
            assert!(verify(&log.replace(label, bad), &plan, &source).is_err());
        }
        for offset in 371..391 {
            let mut changed = source.clone();
            changed[offset] ^= 1;
            let mut altered = plan;
            altered[3] = linux_loader_entry_artifact::fnv64(&changed);
            let updated = log
                .replace(&plan[3].to_string(), &altered[3].to_string())
                .replace(label, &hex(changed[371..391].iter().copied()));
            assert!(
                verify(&updated, &altered, &changed).is_err(),
                "label byte {offset}"
            );
        }
        for (index, value) in [(24, 3), (24, 5), (54, 19)] {
            let mut altered = plan;
            altered[index] = value;
            assert!(verify(&log, &altered, &source).is_err());
        }
    }

    #[test]
    fn access_requires_one_initialized_read_only_path_including_its_nul() {
        let (log, plan, source) = fixture();
        // Rehash the modified file and change the journal to agree with
        // it. Neither can redefine the pinned pathname or its terminator.
        for offset in 355..368 {
            let mut changed = source.clone();
            changed[offset] ^= 1;
            let mut altered = plan;
            altered[3] = linux_loader_entry_artifact::fnv64(&changed);
            let updated = log
                .replace(&plan[3].to_string(), &altered[3].to_string())
                .replace(
                    "2f6465762f7572616e646f6d00",
                    &hex(changed[355..368].iter().copied()),
                );
            assert!(
                verify(&updated, &altered, &changed).is_err(),
                "source byte {offset}"
            );
        }
        for (index, value) in [
            (17, 0), // no owner
            (17, u64::MAX),
            (18, 3), // writable
            (18, 5), // executable
            (44, u64::MAX),
            (44, source.len() as u64 - 13), // end escapes the file
            (45, 13),                       // terminator in uninitialized tail
            (45, u64::MAX),
        ] {
            let mut altered = plan;
            altered[index] = value;
            assert!(
                verify(&log, &altered, &source).is_err(),
                "plan[{index}]={value}"
            );
        }
        // A second owner of the page or of just the final NUL is ambiguous.
        for (index, alias) in [(25, [0x6000_a000, 1, 1]), (67, [0x6000_ab32, 367, 1])] {
            let mut altered = plan;
            altered[index..index + 3].copy_from_slice(&alias);
            assert!(
                verify_retained_name(&altered, &source, access_address, access_path).is_err(),
                "alias at {index}"
            );
        }
    }

    #[test]
    fn entropy_receipt_permits_only_metadata_and_the_full_return() {
        let (log, plan, source) = fixture();
        let provider = r#""provider":"rdrand""#;
        assert_eq!(log.matches(provider).count(), 14);
        for field in ["payload", "digest"] {
            let extra = log.replace(provider, &format!(r#"{provider},"{field}":"""#));
            assert!(verify(&extra, &plan, &source).is_err());
        }
        // The next launch may attest to the guard check, never its value.
        let guard = r#""stack_guard_verified":true"#;
        assert_eq!(log.matches(guard).count(), 12);
        let extra = log.replace(guard, &format!(r#"{guard},"stack_guard_hex":"00""#));
        assert!(verify(&extra, &plan, &source).is_err());
        // Even a consistent short result in the boundary, receipt and
        // restored RAX cannot replace the committed 40-byte write.
        for (call, reply) in call_rows(8).skip(1) {
            let mut lines = log.lines().map(str::to_owned).collect::<Vec<_>>();
            for index in [call, reply] {
                assert!(lines[index].contains(r#""result_bits":40"#));
                lines[index] = lines[index].replace(r#""result_bits":40"#, r#""result_bits":39"#);
            }
            change_word(&mut lines[reply], "frame_after_hex", 0, 40, 39);
            assert!(verify(&lines.join("\n"), &plan, &source).is_err());
        }
    }

    #[test]
    fn each_byte_of_requests_frames_correlations_and_readbacks_is_checked() {
        let (log, plan, source) = fixture();
        // Keep each mutation on the real JSON and call validation path.
        // Parse the unchanged boundaries once for all byte permutations.
        let calls = log
            .lines()
            .filter(|line| line.contains(boundary))
            .map(|line| json_parser::new(line).parse_record().unwrap())
            .collect::<Vec<_>>();
        for (field, bytes, count) in [
            ("request_hex", 80, 261),
            ("frame_before_hex", 176, 261),
            ("frame_after_hex", 176, 261),
            ("correlation_hex", 32, 240),
            ("next_correlation_hex", 32, 240),
            ("stack_hex", 72, 20),
            ("path_hex", 13, 15),
            ("name_hex", 16, 25),
        ] {
            let prefix = format!(r#""{field}":""#);
            assert_eq!(log.matches(&prefix).count(), count);
            for line in log.lines().filter(|line| line.contains(&prefix)) {
                let record = json_parser::new(line).parse_record().unwrap();
                let event = required_string(&record, "Android evidence", "event").unwrap();
                let scenario = required_number(&record, event, "scenario").unwrap();
                let sequence = required_number(&record, event, "sequence").unwrap();
                let call = calls
                    .iter()
                    .find(|call| {
                        call["scenario"] == record["scenario"]
                            && call["sequence"] == record["sequence"]
                    })
                    .unwrap();
                let (_, _, raw, native_calls) = launches[scenario as usize];
                let run = lifetime {
                    scenario,
                    returns: raw - 1,
                    native_calls,
                };
                let check = |evidence: &structured_record| {
                    verify_call(call, evidence, event, run, sequence, &plan, &source)
                };
                check(&record).unwrap();
                let bytes = match (field, event) {
                    ("name_hex", stack_name_reply) => 20,
                    ("name_hex", bss_name_reply) => 5,
                    ("name_hex", allocator_name_reply) => 27,
                    _ => bytes,
                };
                assert_eq!(
                    required_string(&record, event, field).unwrap().len(),
                    2 * bytes
                );
                let start = line.find(&prefix).unwrap() + prefix.len();
                for index in (start..start + 2 * bytes).step_by(2) {
                    let mut changed = line.as_bytes().to_vec();
                    changed[index] = if changed[index] == b'0' { b'1' } else { b'0' };
                    let changed = std::str::from_utf8(&changed).unwrap();
                    let altered = json_parser::new(changed).parse_record().unwrap();
                    assert!(check(&altered).is_err(), "{field} at {index}");
                    if index == start {
                        assert!(verify(&log.replace(line, changed), &plan, &source).is_err());
                    }
                }
            }
        }
    }

    #[test]
    fn all_syscall_sites_require_real_initialized_instructions() {
        // The fixture places gettid at offset 0 and the merged span at 396.
        for offset in [
            1,
            397,
            397 + 0x5d,
            397 + 0x1fd,
            397 + 0x27d,
            397 + 0x63d,
            397 + 0x860,
            397 + 0x10dd,
            397 + 0x157d,
            397 + 0x163d,
            397 + 0x16bd,
        ] {
            let (log, mut plan, mut source) = fixture();
            let prior = plan[3].to_string();
            source[offset] = 0x90;
            plan[3] = linux_loader_entry_artifact::fnv64(&source);
            let changed = log.replace(&prior, &plan[3].to_string());
            assert!(verify(&changed, &plan, &source).is_err());
        }
    }
}
