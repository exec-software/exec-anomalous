#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(non_camel_case_types, non_upper_case_globals)]

//! Bounded userspace break and declared-absent-path policies.
//! The veil answers brk/access/openat, captures the fourth live pathname, then retires.
//! This supplies no heap growth, general filesystem or Linux exit service.

use anomalous_veil_protocol::{
    caller_read_operation, complete_operation, completion_action, invocation,
    loader_policy::{self, access_outcome, read_error, record_size, startup_policy},
    native_status, request_operation, request_size,
};
use core::{arch::global_asm, panic::PanicInfo, ptr};

global_asm!(include_str!("entry.S"), options(att_syntax));

#[unsafe(no_mangle)]
#[unsafe(link_section = ".data.elf_canary")]
static anomalous_linux_veil_data_canary: u64 = 0x454c_465f_4441_5441;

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
    // The same veil resumes here only after the caller reaches a fresh Linux
    // boundary. The prior native completion has no staged effect or result data.
    assert_eq!(
        (completed.status, completed.value, completed.auxiliary),
        (native_status::ok as u64, 0, 0)
    );
}

fn retire(sequence: u64) -> ! {
    call(
        complete_operation,
        [
            sequence,
            (-38i64) as u64,
            completion_action::retire_caller as u64,
            0,
            0,
            0,
        ],
    );
    // The controller retires this veil and the blocked caller without another
    // userspace return. This is deliberately not Linux exit_group/exit success.
    panic!("unsupported loader retirement returned");
}

fn copy_probes(sequence: u64, source: u64) {
    let mut witness = [0xa5; 24];
    let destination = witness.as_mut_ptr() as u64 + 8;
    let cases = [
        ([0, source, destination, 1, 0, 0], native_status::invalid),
        (
            [sequence - 1, source, destination, 1, 0, 0],
            native_status::invalid,
        ),
        (
            [sequence, source, destination, 0, 0, 0],
            native_status::invalid,
        ),
        (
            [sequence, source, destination, 1, 1, 0],
            native_status::invalid,
        ),
        (
            [sequence, u64::MAX, destination, 1, 0, 0],
            native_status::bad_copy,
        ),
        (
            [sequence, source, 0x400000, 1, 0, 0],
            native_status::bad_copy,
        ),
    ];
    for (arguments, status) in cases {
        let record = call(caller_read_operation, arguments);
        assert_eq!(
            (record.status, record.value, record.auxiliary),
            (status as u64, 0, 0)
        );
        for byte in &witness {
            // SAFETY: Volatile access observes the retained private destination
            // after the gate; optimizer assumptions cannot erase this witness.
            assert_eq!(unsafe { ptr::read_volatile(byte) }, 0xa5);
        }
    }
}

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

#[unsafe(no_mangle)]
extern "C" fn anomalous_linux_veil_run(role: u64, reserved: u64) -> ! {
    assert!(matches!(role, 1 | 2) && reserved == 0);
    let policy = startup(role);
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
    loader_policy::capture_openat_path(fourth, |address| caller_byte(fourth.sequence(), address))
        .expect("incomplete live loader pathname capture");
    // A complete observation grants no namespace answer or Linux return. Any
    // malformed request, read fault or exhausted work reaches the failure UD2.
    retire(fourth.sequence())
}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    // SAFETY: An unexpected path reaches the separately attributed failure UD2.
    unsafe { anomalous_linux_veil_failure_instruction() }
}
