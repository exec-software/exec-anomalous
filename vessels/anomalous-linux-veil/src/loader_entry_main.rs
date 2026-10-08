#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(non_camel_case_types, non_upper_case_globals)]

//! A bounded Linux boundary reporter, not a successful Linux exit service.
//! The real caller's first request is copied through the native protocol. The
//! userspace veil selects ENOSYS and retires that caller through native action2.

use anomalous_veil_protocol::{
    complete_operation, completion_action, invocation, native_status, request_operation,
    request_size,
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

#[unsafe(no_mangle)]
extern "C" fn anomalous_linux_veil_run(role: u64, reserved: u64) -> ! {
    assert!(matches!(role, 1 | 2) && reserved == 0);
    // SAFETY: Both addresses name this task's admitted initialized RW mapping.
    // Volatile reads witness copied data rather than constant-folded values.
    assert_eq!(unsafe { ptr::read_volatile(0x800000 as *const u64) }, role);
    assert_eq!(
        unsafe { ptr::read_volatile(ptr::addr_of!(anomalous_linux_veil_data_canary)) },
        0x454c_465f_4441_5441
    );
    if role == 1 {
        call(5, [0; 6]);
        panic!("native peer exit returned");
    }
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
    call(
        complete_operation,
        [
            request.sequence(),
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
