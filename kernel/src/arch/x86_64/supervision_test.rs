//! Fixed vessel-supervision and destructive-restart proof.

use super::scheduler_test::scheduler_frame;
use super::{exceptions, interrupts};
use crate::time::monotonic_instant;

pub(super) fn run() -> ! {
    fail("supervision_runtime_not_ready")
}

pub(super) fn supervision_is_active() -> bool {
    false
}

pub(super) fn user_interrupt_frame_is_valid(_frame: *const interrupts::interrupt_frame) -> bool {
    false
}

pub(super) fn dispatch_timer_interrupt(
    _frame: *mut interrupts::interrupt_frame,
    _observed_at: monotonic_instant,
) -> Option<*mut interrupts::interrupt_frame> {
    None
}

pub(super) fn contain_expected_user_exception(
    _frame: *mut exceptions::exception_frame,
    _snapshot: exceptions::exception_snapshot,
) -> Option<*mut exceptions::exception_frame> {
    None
}

pub(super) fn reject_unexpected_exception() -> ! {
    fail("unexpected_exception")
}

pub(super) unsafe fn gate_dispatch(_frame: *mut scheduler_frame) -> *mut scheduler_frame {
    fail("supervision_gate_not_ready")
}

fn fail(_reason: &'static str) -> ! {
    super::qemu_exit_failure();
    super::halt_forever()
}
