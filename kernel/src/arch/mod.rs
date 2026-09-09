mod x86_64;

#[cfg(feature = "circle_test")]
pub use x86_64::run_circle_test;
#[cfg(feature = "fault_test")]
pub use x86_64::run_fault_test;
pub use x86_64::{halt_forever, initialize_fault_path, qemu_exit_failure, qemu_exit_success};
