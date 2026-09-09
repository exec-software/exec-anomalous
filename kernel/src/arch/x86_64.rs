use core::arch::{asm, global_asm};

mod address_space;
#[cfg(feature = "circle_test")]
mod circle_test;
mod descriptors;
mod exceptions;
#[cfg(all(feature = "memory_test", not(test)))]
mod memory_test;
mod paging;

global_asm!(
    include_str!("x86_64/exception_entry.S"),
    options(att_syntax)
);
#[cfg(feature = "fault_test")]
global_asm!(
    include_str!("x86_64/fault_test_entry.S"),
    options(att_syntax)
);
#[cfg(feature = "circle_test")]
global_asm!(
    include_str!("x86_64/circle_test_entry.S"),
    options(att_syntax)
);

#[cfg(feature = "smoke_test")]
const qemu_exit_port: u16 = 0xf4;
#[cfg(feature = "smoke_test")]
const qemu_exit_success_value: u32 = 0x10;
#[cfg(feature = "smoke_test")]
const qemu_exit_failure_value: u32 = 0x11;

pub fn halt_forever() -> ! {
    loop {
        // SAFETY: `hlt` is valid at the kernel's current privilege level. The
        // loop tolerates spurious interrupts by halting again.
        unsafe { asm!("hlt", options(nomem, nostack)) };
    }
}

pub fn qemu_exit_success() {
    #[cfg(feature = "smoke_test")]
    write_debug_exit(qemu_exit_success_value);
}

pub fn qemu_exit_failure() {
    #[cfg(feature = "smoke_test")]
    write_debug_exit(qemu_exit_failure_value);
}

pub struct fault_path_state {
    pub vector_count: usize,
    pub double_fault_ist: u8,
    pub nmi_ist: u8,
    pub nmi_masked: bool,
}

pub fn initialize_fault_path() -> fault_path_state {
    let descriptors = descriptors::initialize();
    exceptions::initialize(
        descriptors.code_selector,
        descriptors.double_fault_ist,
        descriptors.nmi_ist,
    );
    fault_path_state {
        vector_count: 32,
        double_fault_ist: descriptors.double_fault_ist,
        nmi_ist: descriptors.nmi_ist,
        nmi_masked: true,
    }
}

pub fn initialize_memory_protections() -> bool {
    paging::enable_and_verify_protections()
}

#[cfg(feature = "fault_test")]
pub fn run_fault_test() {
    exceptions::run_invalid_opcode_test(descriptors::kernel_code_selector)
}

#[cfg(feature = "circle_test")]
pub fn run_circle_test() {
    circle_test::run()
}

#[cfg(all(feature = "memory_test", not(test)))]
pub fn run_memory_test() {
    memory_test::run()
}

#[cfg(feature = "smoke_test")]
fn write_debug_exit(value: u32) {
    // SAFETY: This function only exists in the smoke-test kernel, whose QEMU
    // machine contract reserves port 0xf4 for isa-debug-exit.
    unsafe {
        asm!(
            "out dx, eax",
            in("dx") qemu_exit_port,
            in("eax") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}
