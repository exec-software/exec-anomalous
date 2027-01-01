mod x86_64;

#[cfg(all(feature = "radeon_owner_test", target_os = "none"))]
pub(crate) use x86_64::report_radeon_owner;

// The one's-complement sum, reachable outside `arch` because what a machine
// remembers across a restart carries one over itself. See the note on
// `checksum` itself: one implementation of arithmetic that is easy to get
// wrong and invisible when wrong. Not gated: a record is framed in every
// build, including the test one.
pub(crate) use x86_64::internet_checksum;

#[cfg(all(feature = "desktop_dev", not(test)))]
pub use x86_64::run_bootstrap_presentation;

#[cfg(all(feature = "virtio_network_probe", not(test)))]
#[allow(unused_imports)]
pub use x86_64::{probe_virtio_network, virtio_network_report};

// The idle probe exercises the live stack. Host tests and the standalone
// virtio probe omit that stack, including its timer and firewall state.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub use x86_64::{
    force_one_renewal, hold_one_for_the_idle_loop, hold_one_that_can_be_answered,
    idle_probe_is_over, report_what_attention_has_done, test_the_gate,
};

// Brought up by the kernel proper and behind no feature, so re-exported
// beside the probe rather than under its gate.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
#[allow(unused_imports)]
pub use x86_64::{
    arm_the_device_interrupt, ask_for_an_address, ask_how_the_device_interrupts,
    ask_the_segment_and_listen, ask_to_keep_the_address, ask_what_the_device_signals,
    ask_whether_a_clock_is_running, attend_to_the_network, deliver_what_arrives, firewall_add,
    firewall_default_refuses, firewall_forget_last, firewall_room, firewall_rule, firewall_rules,
    firewall_set_default, give_up_on_what_waited_too_long, network_address_report,
    network_addressed_report, network_armed_report, network_clock_report, network_delivery_report,
    network_device_report, network_expiry_report, network_interrupt_report, network_policy_report,
    network_question_report, network_recall_report, network_renewal_report, network_signal_report,
    network_speech_report, open_network_device, recall_network_neighbour,
    send_to_network_neighbour, set_the_opening_policy, speak_to_network_device,
};

#[allow(unused_imports)]
pub use x86_64::qemu_exit_success;
#[cfg(all(
    feature = "circle_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
pub use x86_64::run_circle_test;
#[cfg(all(
    feature = "control_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub use x86_64::run_control_test;
#[cfg(all(
    feature = "display_vessel_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub use x86_64::run_display_vessel_test;
#[cfg(all(
    feature = "fault_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
pub use x86_64::run_fault_test;
#[cfg(all(
    feature = "input_wait_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub use x86_64::run_input_wait_test;
#[cfg(all(
    feature = "memory_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub use x86_64::run_memory_test;
#[cfg(all(feature = "ny_vessel_test", not(test)))]
pub use x86_64::run_ny_vessel_test;
#[cfg(all(
    feature = "rite_test",
    not(feature = "ny_vessel_test"),
    not(feature = "shell_vessel_test"),
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub use x86_64::run_rite_test;
#[cfg(all(
    feature = "scheduler_test",
    not(feature = "dispatcher_test"),
    not(feature = "supervision_test"),
    not(feature = "shell_vessel_test"),
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub use x86_64::run_scheduler_test;
#[cfg(all(feature = "semantic_surface_presentation_test", not(test)))]
pub use x86_64::run_semantic_surface_presentation_test;
#[cfg(all(
    feature = "semantic_surface_transport_test",
    not(feature = "semantic_surface_presentation_test"),
    not(test)
))]
pub use x86_64::run_semantic_surface_transport_test;
#[cfg(all(
    feature = "shell_vessel_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub use x86_64::run_shell_vessel_test;
#[cfg(all(
    feature = "supervised_renderer_test",
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub use x86_64::run_supervised_renderer_test;
#[cfg(all(
    feature = "supervision_test",
    not(feature = "shell_vessel_test"),
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub use x86_64::run_supervision_test;
pub use x86_64::{
    disable_external_interrupts, enable_external_interrupts, external_interrupts_enabled,
    halt_forever, initialize_external_interrupts, initialize_fault_path,
    initialize_memory_protections, qemu_exit_failure, rearm_keyboard_input_after_loss,
    wait_for_interrupt_if_idle, with_external_interrupts_disabled,
};
#[cfg(all(
    feature = "interrupt_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
pub use x86_64::{
    interrupt_test_force_loss, read_external_interrupt_health, run_interrupt_return_probe,
};

#[cfg(all(
    feature = "workspace_dev",
    not(feature = "dispatcher_test"),
    not(test),
    not(any(
        feature = "fault_test",
        feature = "circle_test",
        feature = "control_test",
        feature = "rite_test",
        feature = "memory_test",
        feature = "interrupt_test",
        feature = "supervision_test",
        feature = "shell_vessel_test",
        feature = "input_wait_test",
        feature = "display_vessel_test",
        feature = "supervised_renderer_test",
        feature = "semantic_surface_transport_test",
        feature = "semantic_surface_presentation_test",
        feature = "desktop_dev"
    ))
))]
pub use x86_64::run_workspace;

#[cfg(all(
    feature = "dispatcher_test",
    not(test),
    not(any(
        feature = "fault_test",
        feature = "circle_test",
        feature = "control_test",
        feature = "rite_test",
        feature = "memory_test",
        feature = "interrupt_test",
        feature = "supervision_test",
        feature = "shell_vessel_test",
        feature = "input_wait_test",
        feature = "display_vessel_test",
        feature = "supervised_renderer_test",
        feature = "semantic_surface_transport_test",
        feature = "semantic_surface_presentation_test",
        feature = "desktop_dev"
    ))
))]
pub use x86_64::run_dispatcher_test;
