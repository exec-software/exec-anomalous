#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(non_camel_case_types, non_upper_case_globals)]

//! Bounded userspace loader policy for the pinned Linux and Android inputs.
//! Native source reads and staged caller copyout publish Linux results through
//! exact delayed acknowledgement; unsupported operations retire the caller.

#[cfg(not(android_observer))]
use anomalous_veil_protocol::{
    caller_read_operation, completion,
    loader_policy::{self, access_outcome, read_error, record_size, startup_policy},
    source_read::{source_binding, source_report},
};
use anomalous_veil_protocol::{
    complete_operation, completion_action, invocation, native_status, request_operation,
    request_size, source_read,
};
use core::{arch::global_asm, panic::PanicInfo, ptr};

#[cfg(not(android_observer))]
mod loader_entry_files;

global_asm!(include_str!("entry.S"), options(att_syntax));

#[unsafe(no_mangle)]
#[unsafe(link_section = ".data.elf_canary")]
static anomalous_linux_veil_data_canary: u64 = 0x454c_465f_4441_5441;

// The host fills only this dedicated inert binding after independently checking
// the original zero record, preserved policy and canary. Volatile reads below
// observe provisioned data; numeric fields alone convey no source authority.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".data.file_source")]
static anomalous_linux_veil_file_source: [u8; source_read::binding_size] =
    [0; source_read::binding_size];

#[unsafe(no_mangle)]
#[unsafe(link_section = ".bss.file_source_report")]
static mut anomalous_linux_veil_file_source_report: [u8; source_read::report_size] =
    [0; source_read::report_size];

#[unsafe(no_mangle)]
#[unsafe(link_section = ".bss.file_source_buffer")]
static mut anomalous_linux_veil_file_source_buffer: [u8; source_read::source_chunk_limit] =
    [0; source_read::source_chunk_limit];

#[cfg(not(android_observer))]
const stack_limit_scenario: u64 = 21;
#[cfg(not(android_observer))]
const first_exit_scenario: u64 = if cfg!(feature = "loader-echo") {
    31
} else if cfg!(feature = "loader-cat") {
    36
} else {
    stack_limit_scenario
};
#[cfg(not(android_observer))]
const last_scenario: u64 = if cfg!(all(feature = "loader-cat", not(feature = "loader-echo"))) {
    first_exit_scenario + 1
} else {
    first_exit_scenario
};
#[cfg(not(android_observer))]
const source_boundary_witness: u64 = 0x801ff8;

#[repr(C)]
struct call_record {
    operation: u64,
    arguments: [u64; 6],
    status: u64,
    value: u64,
    auxiliary: u64,
}

unsafe extern "C" {
    fn anomalous_linux_veil_call(record: *mut call_record);
    fn anomalous_linux_veil_failure_instruction() -> !;
}

// Keep one gate wrapper shared by all loader calls in the eight-page RX image.
#[inline(never)]
fn call(operation: u64, arguments: [u64; 6]) -> call_record {
    let mut record = call_record {
        operation,
        arguments,
        status: u64::MAX,
        value: u64::MAX,
        auxiliary: u64::MAX,
    };
    // SAFETY: The assembly stub preserves the callee-saved registers and writes
    // only the result words of this live, private stack record.
    unsafe { anomalous_linux_veil_call(&mut record) };
    record
}

#[cfg(not(android_observer))]
fn startup(role: u64) -> startup_policy {
    let mut bytes = [0; record_size];
    for (index, byte) in bytes.iter_mut().enumerate() {
        // SAFETY: The complete 128-byte prefix is inside this task's
        // admitted initialized RW mapping. Volatile reads witness copied data.
        *byte = unsafe { ptr::read_volatile((0x800000 + index) as *const u8) };
    }
    startup_policy::decode(&bytes, role).expect("invalid userspace policy record")
}

fn request() -> invocation {
    let mut bytes = [0; request_size];
    let result = call(
        request_operation,
        [bytes.as_mut_ptr() as u64, request_size as u64, 0, 0, 0, 0],
    );
    assert_eq!(result.status, native_status::ok as u64);
    let request = invocation::decode(&bytes).expect("invalid copied Linux invocation");
    assert_eq!(
        (result.value, result.auxiliary),
        (request.sequence(), request_size as u64)
    );
    request
}

#[cfg(not(android_observer))]
fn return_result(sequence: u64, result: u64) {
    let completed = call(
        complete_operation,
        [
            sequence,
            result,
            completion_action::return_to_caller as u64,
            0,
            0,
            0,
        ],
    );
    // The same veil resumes here only after the caller reaches a fresh syscall
    // boundary. The prior native completion has no staged effect or result data.
    assert_eq!(
        (completed.status, completed.value, completed.auxiliary),
        (native_status::ok as u64, sequence, 0)
    );
}

// Earlier checkpoints stop at an unsupported syscall, never a successful exit.
#[cfg(not(android_observer))]
fn retire(sequence: u64) -> ! {
    retire_with(
        sequence,
        completion {
            result_bits: (-38i64) as u64,
            action: completion_action::retire_caller,
            stage_token: 0,
        },
    )
}

// Fold both fixed proposals into their gate calls inside the eight-page image.
#[inline(always)]
#[cfg(not(android_observer))]
fn retire_with(sequence: u64, proposal: completion) -> ! {
    assert!(proposal.action == completion_action::retire_caller && proposal.stage_token == 0);
    call(
        complete_operation,
        [
            sequence,
            proposal.result_bits,
            proposal.action as u64,
            proposal.stage_token,
            0,
            0,
        ],
    );
    // The controller retires both the veil and the blocked caller.
    panic!("loader retirement returned");
}

#[cfg(not(android_observer))]
fn copy_probes(sequence: u64, source: u64) {
    let mut witness = [0xa5; 24];
    let destination = witness.as_mut_ptr() as u64 + 8;
    // Vary exactly one argument per rejected copy.
    for (field, value, status) in [
        (0, 0, native_status::invalid),
        (0, sequence - 1, native_status::invalid),
        (3, 0, native_status::invalid),
        (4, 1, native_status::invalid),
        (1, u64::MAX, native_status::bad_copy),
        (2, 0x400000, native_status::bad_copy),
    ] {
        let mut arguments = [sequence, source, destination, 1, 0, 0];
        arguments[field] = value;
        loader_entry_files::expect_native_reply(
            caller_read_operation,
            arguments,
            (status as u64, 0, 0),
        );
        for byte in &witness {
            // SAFETY: Volatile access observes the retained private destination
            // after the gate; optimizer assumptions cannot erase this witness.
            assert_eq!(unsafe { ptr::read_volatile(byte) }, 0xa5);
        }
    }
}

#[cfg(not(android_observer))]
fn caller_byte(sequence: u64, address: u64) -> Result<u8, read_error> {
    let mut byte = [0; 1];
    let record = call(
        caller_read_operation,
        [sequence, address, byte.as_mut_ptr() as u64, 1, 0, 0],
    );
    if record.status == native_status::ok as u64 {
        assert_eq!((record.value, record.auxiliary), (1, 0));
        Ok(byte[0])
    } else {
        assert_eq!((record.value, record.auxiliary), (0, 0));
        if record.status == native_status::bad_copy as u64 {
            Err(read_error::inaccessible)
        } else {
            Err(read_error::unsupported)
        }
    }
}

#[cfg(not(android_observer))]
fn file_binding() -> source_binding {
    assert_eq!(
        ptr::addr_of!(anomalous_linux_veil_file_source) as u64,
        0x800000 + source_read::binding_offset as u64
    );
    let mut bytes = [0; source_read::binding_size];
    for (index, byte) in bytes.iter_mut().enumerate() {
        // SAFETY: Exact initialized binding retained in this task's RW mapping.
        *byte = unsafe {
            ptr::read_volatile(
                ptr::addr_of!(anomalous_linux_veil_file_source)
                    .cast::<u8>()
                    .add(index),
            )
        };
    }
    source_binding::decode(&bytes).expect("invalid file source binding")
}

#[cfg(not(android_observer))]
fn source_buffer() -> *mut u8 {
    ptr::addr_of_mut!(anomalous_linux_veil_file_source_buffer).cast()
}

#[cfg(not(android_observer))]
fn fill_source_buffer(value: u8) {
    for index in 0..source_read::source_chunk_limit {
        // SAFETY: This task exclusively owns the exact linker-bounded BSS
        // buffer. No Rust reference or source reader survives a native call.
        unsafe { ptr::write_volatile(source_buffer().add(index), value) };
    }
}

#[cfg(not(android_observer))]
fn check_source_buffer(start: usize, value: u8) {
    assert!(start <= source_read::source_chunk_limit);
    for index in start..source_read::source_chunk_limit {
        // SAFETY: Observe the complete retained BSS suffix after each gate.
        assert_eq!(
            unsafe { ptr::read_volatile(source_buffer().add(index)) },
            value
        );
    }
}

#[cfg(not(android_observer))]
fn set_boundary_witness(value: u8) {
    for index in 0..8 {
        // SAFETY: The admitted native RW region covers two complete pages;
        // linker assertions reserve its final eight bytes outside static data.
        unsafe { ptr::write_volatile((source_boundary_witness + index) as *mut u8, value) };
    }
}

#[cfg(not(android_observer))]
fn check_source_canaries(witness: u8) {
    // SAFETY: This admitted RX entry begins with CLD (0xfc), independently
    // inspected by the host. Witness the actual rejected RX destination too.
    assert_eq!(unsafe { ptr::read_volatile(0x400000 as *const u8) }, 0xfc);
    // SAFETY: Existing initialized canary and explicitly reserved RW tail.
    assert_eq!(
        unsafe { ptr::read_volatile(ptr::addr_of!(anomalous_linux_veil_data_canary)) },
        0x454c_465f_4441_5441
    );
    for index in 0..8 {
        assert_eq!(
            unsafe { ptr::read_volatile((source_boundary_witness + index) as *const u8) },
            witness
        );
    }
}

#[cfg(not(android_observer))]
fn source_probe(arguments: [u64; 6], expected: native_status) {
    loader_entry_files::expect_native_reply(
        source_read::source_read_operation,
        arguments,
        (expected as u64, 0, 0),
    );
    check_source_buffer(0, 0xa5);
    check_source_canaries(0xa5);
}

#[cfg(not(android_observer))]
fn source_probes(sequence: u64, binding: source_binding) {
    assert!(sequence > 1 && binding.length() >= source_read::stream_first_chunk as u64);
    let grant = binding.grant();
    let destination = source_buffer() as u64;
    fill_source_buffer(0xa5);
    set_boundary_witness(0xa5);
    // Build each refusal from a fresh valid read. Offset-overflow and
    // cross-boundary probes also use a longer count.
    for (field, value, count, status) in [
        (0, 0, 1, native_status::invalid),
        (0, sequence - 1, 1, native_status::invalid),
        (1, grant + 1, 1, native_status::denied),
        (4, 0, 1, native_status::invalid),
        (
            4,
            source_read::source_chunk_limit as u64 + 1,
            1,
            native_status::invalid,
        ),
        (2, u64::MAX, 2, native_status::invalid),
        (2, binding.length(), 1, native_status::invalid),
        (3, 0x400000, 1, native_status::bad_copy),
        (3, source_boundary_witness, 16, native_status::bad_copy),
        (5, 1, 1, native_status::invalid),
    ] {
        let mut args = [sequence, grant, 0, destination, count, 0];
        args[field] = value;
        source_probe(args, status);
    }
    fill_source_buffer(0);
    set_boundary_witness(0);
    check_source_buffer(0, 0);
    check_source_canaries(0);
}

#[cfg(not(android_observer))]
fn publish_source_report(length: u64, fnv64: u64, chunks: u64) {
    let bytes = source_report::new(length, fnv64, chunks)
        .expect("invalid consumed source report")
        .encode();
    for (index, byte) in bytes.iter().enumerate() {
        // SAFETY: The first dedicated BSS record belongs exclusively to this
        // task. The supervisor observes it only while this task is suspended.
        unsafe {
            ptr::write_volatile(
                ptr::addr_of_mut!(anomalous_linux_veil_file_source_report)
                    .cast::<u8>()
                    .add(index),
                *byte,
            );
        }
    }
}

#[cfg(not(android_observer))]
fn consume_file_source(sequence: u64) {
    let binding = file_binding();
    assert_eq!(
        ptr::addr_of!(anomalous_linux_veil_file_source_report) as u64,
        0x800000 + source_read::report_offset as u64
    );
    assert_eq!(source_buffer() as u64, 0x8000d0);
    source_probes(sequence, binding);
    let mut offset = 0u64;
    let mut hash = source_read::fnv_offset;
    let mut chunks = 0u64;
    while offset < binding.length() {
        let capacity = if offset == 0 {
            source_read::stream_first_chunk
        } else {
            source_read::source_chunk_limit
        };
        let length = (binding.length() - offset).min(capacity as u64) as usize;
        check_source_buffer(0, 0);
        let record = call(
            source_read::source_read_operation,
            [
                sequence,
                binding.grant(),
                offset,
                source_buffer() as u64,
                length as u64,
                0,
            ],
        );
        assert_eq!(
            (record.status, record.value, record.auxiliary),
            (native_status::ok as u64, length as u64, 0)
        );
        for index in 0..length {
            // SAFETY: Successful exact source copy initialized this retained
            // private buffer; hash only bytes actually observed after the gate.
            hash = source_read::hash_byte(hash, unsafe {
                ptr::read_volatile(source_buffer().add(index))
            });
        }
        check_source_buffer(length, 0);
        check_source_canaries(0);
        offset = offset
            .checked_add(length as u64)
            .expect("source offset exhausted");
        chunks = chunks.checked_add(1).expect("source chunks exhausted");
        publish_source_report(offset, hash, chunks);
        fill_source_buffer(0);
    }
    assert_eq!(offset, binding.length());
    assert_eq!(hash, binding.fnv64());
    assert_eq!(
        Some(chunks),
        source_read::stream_chunk_count(binding.length())
    );
    check_source_buffer(0, 0);
    check_source_canaries(0);
}

// Keep Android assertions on one panic path so the observer fits one RX page.
// All staged Android replies, including negative probes, check the complete
// native receipt. Keep one copy of the gate and comparison for each profile.
#[cfg(android_observer)]
#[inline(never)]
fn android_checked_call(
    operation: u64,
    arguments: [u64; 6],
    status: native_status,
    value: u64,
    auxiliary: u64,
) -> u64 {
    let reply = call(operation, arguments);
    assert!(reply.status == status as u64 && reply.value == value && reply.auxiliary == auxiliary);
    reply.value
}

#[cfg(android_observer)]
#[inline(never)]
fn android_complete(sequence: u64, result: u64, token: u64, status: native_status) -> u64 {
    let receipt = if status == native_status::ok {
        sequence
    } else {
        0
    };
    android_checked_call(
        complete_operation,
        [
            sequence,
            result,
            completion_action::return_to_caller as u64,
            token,
            0,
            0,
        ],
        status,
        receipt,
        0,
    )
}

// All three address stages return the pending ticket on success. Only
// the entropy proposal also acknowledges a byte count. A refusal must
// leave both receipt words zero.
#[cfg(android_observer)]
#[inline(never)]
fn android_address_stage(
    operation: u64,
    sequence: u64,
    address: u64,
    status: native_status,
) -> u64 {
    use anomalous_veil_protocol::{
        caller_fs_stage_operation,
        entropy_stage::{caller_entropy_stage_operation, entropy_bytes, entropy_stage_call},
        exit_word_stage::{caller_exit_word_stage_operation, exit_word_stage_call},
    };
    let (arguments, length) = match operation {
        caller_fs_stage_operation => ([sequence, address, 0, 0, 0, 0], 0),
        caller_exit_word_stage_operation => {
            (exit_word_stage_call::arguments_for(sequence, address), 0)
        }
        caller_entropy_stage_operation => (
            entropy_stage_call::arguments_for(sequence, address),
            entropy_bytes,
        ),
        _ => unreachable!(),
    };
    let (token, bytes) = if status == native_status::ok {
        (sequence, length)
    } else {
        (0, 0)
    };
    android_checked_call(operation, arguments, status, token, bytes)
}

#[cfg(android_observer)]
#[inline(never)]
fn android_read(sequence: u64, source: u64, destination: u64, length: u64, status: native_status) {
    let copied = if status == native_status::ok {
        length
    } else {
        0
    };
    android_checked_call(
        anomalous_veil_protocol::caller_read_operation,
        [sequence, source, destination, length, 0, 0],
        status,
        copied,
        0,
    );
}

// This is the temporary block built by the pinned x86-64 Bionic linker
// before relocation. Only this userspace profile knows its private layout.
#[cfg(android_observer)]
fn android_thread_pointer(first: invocation, scenario: u64) -> u64 {
    use anomalous_veil_protocol::caller_fs_stage_operation;

    let sequence = first.sequence();
    let base = first.arguments()[1];
    // A mapped program page cannot serve as a writable stack TCB.
    android_address_stage(
        caller_fs_stage_operation,
        sequence,
        0x4000_0000,
        native_status::invalid,
    );
    let mut block = [0u64; 9];
    let length = core::mem::size_of_val(&block) as u64;
    android_read(
        sequence,
        base,
        block.as_mut_ptr() as u64,
        length,
        native_status::ok,
    );
    assert!(block[0] == base && block[1] == 0x6019_d088 && block[8] == 0x6001_5058);
    let token = android_address_stage(caller_fs_stage_operation, sequence, base, native_status::ok);

    // The wrong token must leave the real proposal pending. The exact
    // completion returns here only after the caller's next SYSCALL.
    android_complete(sequence, 0, token + 1, native_status::invalid);
    let acknowledged = android_complete(sequence, 0, token, native_status::ok);
    let second = request();
    if scenario >= 2 {
        android_identity(second, acknowledged, token, scenario)
    } else {
        assert!(second.sequence() == 2 && second.number() == 39); // getpid
        second.sequence()
    }
}

#[cfg(android_observer)]
fn android_identity(getpid: invocation, acknowledged: u64, fs_token: u64, scenario: u64) -> u64 {
    use anomalous_veil_protocol::loader_anonymous_policy::android_thread_storage;
    use anomalous_veil_protocol::loader_tid_policy::android_initial_thread;

    let leader = android_initial_thread::at_getpid(getpid, acknowledged).unwrap();
    // The committed FS token cannot travel with an ordinary scalar reply.
    android_complete(
        getpid.sequence(),
        leader.pid(),
        fs_token,
        native_status::invalid,
    );
    let pid_receipt = android_complete(getpid.sequence(), leader.pid(), 0, native_status::ok);
    let gettid = request();
    let tid = leader.gettid(gettid, pid_receipt).unwrap();
    let tid_receipt = android_complete(gettid.sequence(), tid, 0, native_status::ok);

    let mapping = request();
    let intent = android_thread_storage(mapping, tid_receipt).unwrap();
    if scenario >= 3 {
        android_mapping(intent, tid, scenario)
    } else {
        mapping.sequence()
    }
}

// All three placements reject a changed length, a duplicate stage and a
// completion naming the wrong base. Share the full exchange in one RX page.
#[cfg(android_observer)]
#[inline(never)]
fn android_publish_mapping(
    intent: anomalous_veil_protocol::loader_anonymous_policy::anonymous_mapping_intent,
    wrong_length: u64,
    expected_base: u64,
    rounded_length: u64,
    wrong_base: u64,
) -> (u64, u64) {
    use anomalous_veil_protocol::anonymous_mapping::{
        anonymous_mapping_call, anonymous_mapping_operation,
    };

    let sequence = intent.sequence();
    let stage = |length, status, base, bytes| {
        android_checked_call(
            anonymous_mapping_operation,
            anonymous_mapping_call::arguments_for(sequence, length),
            status,
            base,
            bytes,
        )
    };
    stage(wrong_length, native_status::invalid, 0, 0);
    let length = intent.byte_length();
    let base = stage(length, native_status::ok, expected_base, rounded_length);
    stage(length, native_status::invalid, 0, 0);
    android_complete(sequence, wrong_base, sequence, native_status::invalid);
    let receipt = android_complete(sequence, base, sequence, native_status::ok);
    (base, receipt)
}

#[cfg(android_observer)]
fn android_mapping(
    intent: anomalous_veil_protocol::loader_anonymous_policy::anonymous_mapping_intent,
    tid: u64,
    scenario: u64,
) -> u64 {
    use anomalous_veil_protocol::source_mapping::page_size;

    // The Linux two-page length must not reserve this Bionic request.
    const thread_base: u64 = 0x1_0000_0000;
    let (base, receipt) = android_publish_mapping(
        intent,
        2 * page_size,
        thread_base,
        intent.byte_length(),
        thread_base + page_size,
    );

    let registration = request();
    let address =
        anomalous_veil_protocol::loader_tid_policy::android_set_tid_address(registration, receipt)
            .unwrap();
    if scenario == 3 {
        return registration.sequence();
    }
    android_register(
        registration.sequence(),
        address,
        base,
        receipt,
        tid,
        scenario,
    )
}

#[cfg(android_observer)]
fn android_register(
    sequence: u64,
    address: u64,
    mapping_base: u64,
    mapping_token: u64,
    tid: u64,
    scenario: u64,
) -> u64 {
    use anomalous_veil_protocol::{
        exit_word_stage::caller_exit_word_stage_operation,
        loader_tid_policy::android_registered_gettid,
    };

    let stage = |word, status| {
        android_address_stage(caller_exit_word_stage_operation, sequence, word, status)
    };
    // The temporary TLS pages are writable, but the registered TID word
    // belongs to the linker. Preserve the accepted proposal across retries.
    stage(mapping_base, native_status::invalid);
    let token = stage(address, native_status::ok);
    stage(address, native_status::invalid);
    android_complete(sequence, tid, mapping_token, native_status::invalid);
    android_complete(sequence, tid + 1, token, native_status::invalid);
    let receipt = android_complete(sequence, tid, token, native_status::ok);

    let gettid = request();
    let same_tid = android_registered_gettid(gettid, receipt, tid).unwrap();
    if scenario == 4 {
        return gettid.sequence();
    }
    // A scalar gettid cannot spend the committed registration token.
    android_complete(gettid.sequence(), same_tid, token, native_status::invalid);
    let acknowledged = android_complete(gettid.sequence(), same_tid, 0, native_status::ok);
    let access = request();
    if scenario == 5 {
        assert!(access.sequence() == 7);
        return access.sequence();
    }
    android_access(access, acknowledged, mapping_base, token, scenario)
}

#[cfg(android_observer)]
fn android_access(
    access: invocation,
    acknowledged: u64,
    mapping_base: u64,
    spent_token: u64,
    scenario: u64,
) -> u64 {
    use anomalous_veil_protocol::loader_policy::android_faccessat;

    let sequence = access.sequence();
    let result = android_faccessat(access, acknowledged, |address| {
        let mut bytes = [0xa5u8; 13];
        let length = bytes.len() as u64;
        let destination = bytes.as_mut_ptr() as u64;
        let read = |ticket, source, status| {
            android_read(ticket, source, destination, length, status);
        };
        // Neither a stale ticket nor a different mapped source may touch
        // the same private buffer that will receive the real pathname.
        for (ticket, source) in [(acknowledged, address), (sequence, mapping_base)] {
            read(ticket, source, native_status::invalid);
            for byte in &bytes {
                // SAFETY: This task retains the initialized destination
                // across both calls. Observe each byte after each refusal.
                assert!(unsafe { ptr::read_volatile(byte) } == 0xa5);
            }
        }
        read(sequence, address, native_status::ok);
        Some(bytes)
    })
    .unwrap();
    android_complete(sequence, result, spent_token, native_status::invalid);
    let receipt = android_complete(sequence, result, 0, native_status::ok);
    let next = request();
    if scenario == 6 {
        assert!(next.sequence() == 8);
        return next.sequence();
    }
    android_entropy(next, receipt, mapping_base, scenario)
}

#[cfg(android_observer)]
fn android_entropy(
    getrandom: invocation,
    acknowledged: u64,
    mapping_base: u64,
    scenario: u64,
) -> u64 {
    use anomalous_veil_protocol::{
        entropy_stage::{caller_entropy_stage_operation, entropy_bytes},
        loader_getrandom_policy::android_getrandom,
    };

    let address = android_getrandom(getrandom, acknowledged).unwrap();
    let sequence = getrandom.sequence();
    // The stale ticket and temporary TLS mapping cannot designate this
    // stack buffer. No payload is supplied to or read back by the observer.
    let stage = |ticket, destination, status| {
        android_address_stage(caller_entropy_stage_operation, ticket, destination, status)
    };
    stage(acknowledged, address, native_status::invalid);
    stage(sequence, mapping_base, native_status::invalid);
    let token = stage(sequence, address, native_status::ok);
    stage(sequence, address, native_status::invalid);
    android_complete(
        sequence,
        entropy_bytes,
        acknowledged,
        native_status::invalid,
    );
    android_complete(sequence, entropy_bytes - 1, token, native_status::invalid);
    // This delayed receipt must also acknowledge the full copied length.
    let receipt = android_checked_call(
        complete_operation,
        [
            sequence,
            entropy_bytes,
            completion_action::return_to_caller as u64,
            token,
            0,
            0,
        ],
        native_status::ok,
        sequence,
        entropy_bytes,
    );
    let next = request();
    if scenario == 7 {
        assert!(next.sequence() == 9);
        return next.sequence();
    }
    android_second_mapping(next, receipt, mapping_base, scenario)
}

#[cfg(android_observer)]
fn android_second_mapping(
    mapping: invocation,
    acknowledged: u64,
    first_base: u64,
    scenario: u64,
) -> u64 {
    use anomalous_veil_protocol::{loader_anonymous_policy, source_mapping::page_size};

    let intent = loader_anonymous_policy::android_second_mapping(mapping, acknowledged).unwrap();
    // A page-sized request and the still-live TLS base both describe
    // different placements. Neither can complete this allocation.
    let (base, receipt) =
        android_publish_mapping(intent, page_size, 0x1_4000_0000, page_size, first_base);
    let name = request();
    assert!(name.sequence() == 10 && name.number() == 157); // prctl
    if scenario == 8 {
        return name.sequence();
    }
    android_name_mapping(name, receipt, base, intent.byte_length(), scenario)
}

// PR_SET_VMA, PR_SET_VMA_ANON_NAME. Bionic passes the same address and
// byte count as the second allocation. The supervisor reads the live label.
#[cfg(android_observer)]
fn android_name_mapping(
    name: invocation,
    receipt: u64,
    base: u64,
    bytes: u64,
    scenario: u64,
) -> u64 {
    assert!(receipt == 9);
    assert!(matches!(
        name.arguments(),
        [0x5356_4d41, 0, address, length, 0x6000_1789, 0]
            if address == base && length == bytes
    ));
    let receipt = android_zero_reply(name.sequence());
    // Only the pid is an input to sched_getscheduler. The supervisor
    // withholds unrelated registers after random-state initialization.
    let next = request();
    assert!(next.sequence() == receipt + 1 && next.number() == 145 && next.arguments()[0] == 0);
    if scenario == 9 {
        return next.sequence();
    }
    // The fixture has one ordinary thread. Return SCHED_OTHER (0) without
    // querying or changing the host scheduler.
    let receipt = android_zero_reply(next.sequence());
    let allocation = request();
    let intent = anomalous_veil_protocol::loader_anonymous_policy::android_stack_mapping(
        allocation, receipt,
    )
    .unwrap();
    if scenario == 10 {
        return allocation.sequence();
    }
    // The guard alone is too short. A reply reusing the still-live
    // random-state address cannot complete this new allocation either.
    let (stack, receipt) =
        android_publish_mapping(intent, 16_384, 6 << 30, intent.byte_length(), base);
    let protection = request();
    assert!(protection.sequence() == receipt + 1 && protection.number() == 10);
    assert!(matches!(protection.arguments(), [address, 16_384, 0, 0, 0, 0] if address == stack));
    protection.sequence()
}

// Naming and the scheduling query both reject result 1 first. The
// successful zero reply must acknowledge the pending sequence.
#[cfg(android_observer)]
#[inline(never)]
fn android_zero_reply(sequence: u64) -> u64 {
    android_complete(sequence, 1, 0, native_status::invalid);
    android_complete(sequence, 0, 0, native_status::ok)
}

#[cfg(android_observer)]
#[unsafe(no_mangle)]
extern "C" fn anomalous_linux_veil_run(role: u64, scenario: u64) -> ! {
    assert!(matches!(role, 1 | 2) && scenario <= 11);
    // SAFETY: The initialized canary follows the inert 128-byte prefix.
    assert!(
        unsafe { ptr::read_volatile(ptr::addr_of!(anomalous_linux_veil_data_canary)) }
            == 0x454c_465f_4441_5441
    );
    if role == 1 {
        call(5, [0; 6]);
        panic!("native peer exit returned");
    }
    let first = request();
    assert!(first.sequence() == 1 && first.number() == 158);
    assert!(matches!(
        first.arguments(),
        [0x1002, 0x7fff_0000_fe28, 0, 0, 0, 0]
    ));
    let held = if scenario == 0 {
        first.sequence()
    } else {
        android_thread_pointer(first, scenario)
    };
    call(
        complete_operation,
        [held, 0, completion_action::retire_caller as u64, 0, 0, 0],
    );
    panic!("Android observer retirement returned");
}

#[cfg(not(android_observer))]
#[unsafe(no_mangle)]
extern "C" fn anomalous_linux_veil_run(role: u64, reserved: u64) -> ! {
    assert!(matches!(role, 1 | 2) && reserved <= last_scenario);
    let policy = startup(role);
    #[cfg(feature = "loader-echo")]
    assert!(reserved >= stack_limit_scenario && policy.initial_break() == 0x4000_a000);
    #[cfg(all(feature = "loader-cat", not(feature = "loader-echo")))]
    assert!(reserved >= 29 && policy.initial_break() == 0x4000_b000);
    // SAFETY: This is the inspected initialized canary after the policy prefix.
    assert_eq!(
        unsafe { ptr::read_volatile(ptr::addr_of!(anomalous_linux_veil_data_canary)) },
        0x454c_465f_4441_5441
    );
    if role == 1 {
        call(5, [0; 6]);
        panic!("native peer exit returned");
    }
    let first = request();
    // Only arg0 belongs to brk; unused argument registers are not constrained.
    assert_eq!((first.number(), first.arguments()[0]), (12, 0));
    return_result(first.sequence(), policy.initial_break());
    let second = request();
    assert!(second.sequence() > first.sequence());
    assert_eq!((second.number(), second.arguments()[1]), (21, 4));
    copy_probes(second.sequence(), second.arguments()[0]);
    match loader_policy::evaluate_access(policy, second, |address| {
        caller_byte(second.sequence(), address)
    }) {
        access_outcome::returned(result) => return_result(second.sequence(), result as u64),
        access_outcome::unsupported => retire(second.sequence()),
    }
    let third = request();
    assert!(third.sequence() > second.sequence());
    assert_eq!(third.number(), 257);
    copy_probes(third.sequence(), third.arguments()[1]);
    match loader_policy::evaluate_openat(policy, third, |address| {
        caller_byte(third.sequence(), address)
    }) {
        access_outcome::returned(result) => return_result(third.sequence(), result as u64),
        access_outcome::unsupported => retire(third.sequence()),
    }
    let fourth = request();
    assert!(fourth.sequence() > third.sequence());
    // Each probe and subsequent byte read authenticates this new suspended
    // invocation. No source snapshot can reconstruct its live stack contents.
    copy_probes(fourth.sequence(), fourth.arguments()[1]);
    let mut path = [0; loader_policy::pathname_read_budget];
    let mut copied = 0;
    let length = loader_policy::capture_openat_path(fourth, |address| {
        let byte = caller_byte(fourth.sequence(), address)?;
        path[copied] = byte;
        copied += 1;
        Ok(byte)
    })
    .expect("incomplete live loader pathname capture");
    consume_file_source(fourth.sequence());
    loader_entry_files::run(fourth, &mut path, length - 1, reserved, policy)
}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    // SAFETY: An unexpected path reaches the separately attributed failure UD2.
    unsafe { anomalous_linux_veil_failure_instruction() }
}
