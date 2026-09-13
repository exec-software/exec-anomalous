mod x86_64;

#[cfg(feature = "circle_test")]
pub use x86_64::run_circle_test;
#[cfg(all(feature = "control_test", not(test)))]
pub use x86_64::run_control_test;
#[cfg(feature = "fault_test")]
pub use x86_64::run_fault_test;
#[cfg(all(feature = "memory_test", not(test)))]
pub use x86_64::run_memory_test;
#[cfg(all(feature = "rite_test", not(feature = "shell_vessel_test"), not(test)))]
pub use x86_64::run_rite_test;
#[cfg(all(
    feature = "scheduler_test",
    not(feature = "supervision_test"),
    not(feature = "shell_vessel_test"),
    not(test)
))]
pub use x86_64::run_scheduler_test;
#[cfg(all(feature = "shell_vessel_test", not(test)))]
pub use x86_64::run_shell_vessel_test;
#[cfg(all(
    feature = "supervision_test",
    not(feature = "shell_vessel_test"),
    not(test)
))]
pub use x86_64::run_supervision_test;
pub use x86_64::{
    disable_external_interrupts, enable_external_interrupts, external_interrupts_enabled,
    halt_forever, initialize_external_interrupts, initialize_fault_path,
    initialize_memory_protections, qemu_exit_failure, qemu_exit_success,
    rearm_keyboard_input_after_loss, wait_for_interrupt_if_idle, with_external_interrupts_disabled,
};
#[cfg(feature = "interrupt_test")]
pub use x86_64::{
    interrupt_test_force_loss, read_external_interrupt_health, run_interrupt_return_probe,
};
