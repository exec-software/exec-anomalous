#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(non_camel_case_types, non_upper_case_globals)]

//! A bounded userspace brk-query policy followed by boundary retirement.
//! The host declares the initial break as personality data. The veil answers
//! one real brk(0), then retires the caller at its next copied Linux request.
//! This supplies neither heap growth nor a successful Linux exit service.

use anomalous_veil_protocol::{
    complete_operation, completion_action, invocation, native_status, request_operation,
    request_size,
};
use core::{arch::global_asm, panic::PanicInfo, ptr};

global_asm!(include_str!("entry.S"), options(att_syntax));

const policy_magic: u64 = u64::from_le_bytes(*b"ANLPOL01");
const policy_size: usize = 128;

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

fn initial_break(role: u64) -> u64 {
    let mut words = [0; policy_size / 8];
    for (index, word) in words.iter_mut().enumerate() {
        // SAFETY: The aligned 128-byte prefix is entirely inside this task's
        // admitted initialized RW mapping. Volatile reads witness copied data.
        *word = unsafe { ptr::read_volatile((0x800000 + index * 8) as *const u64) };
    }
    assert_eq!(words[..4], [role, policy_magic, 1, policy_size as u64]);
    assert!(words[4] != 0 && words[4] & 4095 == 0 && words[4] < 1 << 47);
    assert!(words[5..].iter().all(|word| *word == 0));
    words[4]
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

#[unsafe(no_mangle)]
extern "C" fn anomalous_linux_veil_run(role: u64, reserved: u64) -> ! {
    assert!(matches!(role, 1 | 2) && reserved == 0);
    let initial_break = initial_break(role);
    // SAFETY: This address names the separately inspected initialized canary
    // immediately after the task's complete reserved policy prefix.
    assert_eq!(
        unsafe { ptr::read_volatile(ptr::addr_of!(anomalous_linux_veil_data_canary)) },
        0x454c_465f_4441_5441
    );
    if role == 1 {
        call(5, [0; 6]);
        panic!("native peer exit returned");
    }
    let first = request();
    // Linux brk consumes only arg0. Real loader calls leave nonzero values in
    // unused argument registers, which are not part of this policy decision.
    assert_eq!((first.number(), first.arguments()[0]), (12, 0));
    let completed = call(
        complete_operation,
        [
            first.sequence(),
            initial_break,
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
    let second = request();
    assert!(second.sequence() > first.sequence());
    call(
        complete_operation,
        [
            second.sequence(),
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

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    // SAFETY: An unexpected path reaches the separately attributed failure UD2.
    unsafe { anomalous_linux_veil_failure_instruction() }
}
