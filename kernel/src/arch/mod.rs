mod x86_64;

#[cfg(feature = "circle_test")]
pub use x86_64::run_circle_test;
#[cfg(feature = "fault_test")]
pub use x86_64::run_fault_test;
#[cfg(all(feature = "memory_test", not(test)))]
pub use x86_64::run_memory_test;
pub use x86_64::{
    halt_forever, initialize_fault_path, initialize_memory_protections, qemu_exit_failure,
    qemu_exit_success,
};
