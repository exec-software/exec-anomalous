use core::arch::asm;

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
