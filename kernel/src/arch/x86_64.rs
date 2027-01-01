#[cfg(feature = "native_renderer_persistence_test")]
mod native_conversation_store;
#[cfg(any(
    test,
    all(
        feature = "native_durable_test",
        any(
            not(feature = "native_interactive_editor_test"),
            feature = "native_durable_failure_test"
        ),
        not(any(feature = "native_relaunch_test", feature = "elf_application_test"))
    )
))]
mod native_durable_fixture;
#[cfg(any(test, feature = "native_enigma_store_test"))]
mod native_enigma_store;
#[cfg(all(feature = "native_enigma_store_test", not(test)))]
mod native_enigma_store_proof;
#[cfg(any(
    test,
    feature = "native_editor_workspace_test",
    all(
        feature = "native_interactive_editor_test",
        not(any(
            feature = "native_durable_failure_test",
            feature = "native_relaunch_test",
            feature = "elf_application_test"
        ))
    )
))]
mod native_interactive_fixture;
#[cfg(feature = "native_provider_activation_test")]
mod native_provider_entropy;
#[cfg(any(
    test,
    feature = "native_editor_workspace_test",
    feature = "native_enigma_store_test",
    feature = "native_setup_completion_test",
    feature = "native_setup_bridge_test",
    all(
        feature = "native_durable_test",
        not(any(feature = "native_relaunch_test", feature = "elf_application_test"))
    )
))]
mod native_storage_device;
use core::arch::{asm, global_asm};

#[cfg(all(
    feature = "memory_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
mod active_mapping_test;
mod address_space;
#[cfg(all(test, feature = "android_linker_test"))]
#[path = "x86_64/linux_loader_entry_runtime/android_altstack_binding.rs"]
mod android_altstack_binding;
#[cfg(all(test, feature = "android_linker_test"))]
#[path = "x86_64/linux_loader_entry_runtime/android_exit_word.rs"]
mod android_exit_word;
#[cfg(feature = "android_linker_test")]
mod android_globals;
#[cfg(all(test, feature = "android_linker_test"))]
#[path = "x86_64/owned_execution/android_name.rs"]
mod android_name;
#[cfg(all(test, feature = "android_linker_test"))]
#[path = "x86_64/linux_loader_entry_runtime/android_projection.rs"]
mod android_projection;
#[cfg(all(test, feature = "android_linker_test"))]
#[path = "x86_64/linux_loader_entry_runtime/android_random.rs"]
mod android_random;
#[cfg(test)]
#[path = "x86_64/linux_loader_entry_runtime/android_stack.rs"]
mod android_stack;
#[cfg(any(
    test,
    feature = "application_profile_test",
    feature = "owned_workspace_cpu_test",
    feature = "ny_console_fp_loader_test"
))]
mod application_cpu;
#[cfg(any(test, feature = "application_profile_test"))]
#[cfg_attr(feature = "linux_loader_entry_test", allow(dead_code))]
mod application_fault;
// The same gate its consumers carry: `owned_execution` is itself excluded
// from default and several test builds, and `prepared_launch`'s retained
// arena kind uses exactly this condition. `test` keeps the pure golden tests
// reachable under `cargo test --lib` with no features.
// The fault controller takes precedence over owned execution, so geometry
// may compile without a live consumer when those proof features are combined.
#[cfg(any(
    test,
    feature = "owned_dispatcher_test",
    feature = "owned_workspace_test"
))]
#[cfg_attr(feature = "fault_test", allow(dead_code))]
mod arena_profile;
#[cfg(any(
    feature = "android_linker_test",
    feature = "native_provider_activation_test"
))]
mod bounded_rdrand;
#[cfg(all(
    feature = "circle_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
mod circle_test;
#[cfg(all(
    feature = "control_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
mod control_test;
// The all-features lint/link job runs the higher-priority presentation proof.
// A dispatcher build must select exactly one foreign SYSCALL personality.
#[cfg(all(
    feature = "darwin_application_test",
    feature = "linux_application_test",
    not(feature = "semantic_surface_presentation_test")
))]
compile_error!("select either the Darwin or the Linux application personality");
#[cfg(feature = "darwin_application_test")]
mod darwin_application_fixture;
#[cfg(feature = "darwin_discovery_test")]
mod darwin_discovery;
#[cfg(all(feature = "darwin_dynamic_test", not(feature = "darwin_startup_test")))]
mod darwin_dynamic_fixture;
#[cfg(feature = "darwin_startup_test")]
mod darwin_startup_fixture;
#[cfg(feature = "darwin_startup_test")]
use darwin_startup_fixture as darwin_dynamic_fixture;
#[cfg(feature = "darwin_application_test")]
mod darwin_mapping;
#[cfg(feature = "darwin_runtime_test")]
mod darwin_runtime_fixture;
mod descriptors;
#[cfg(all(
    feature = "dispatcher_test",
    not(feature = "owned_dispatcher_test"),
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
mod dispatcher_runtime;
#[cfg(all(
    feature = "owned_dispatcher_test",
    not(feature = "application_profile_test"),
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
#[cfg(not(feature = "owned_multi_region_test"))]
#[path = "x86_64/owned_dispatcher_runtime.rs"]
mod dispatcher_runtime;
#[cfg(all(
    feature = "owned_dispatcher_test",
    not(feature = "application_profile_test"),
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
#[cfg(feature = "owned_multi_region_test")]
#[path = "x86_64/owned_multi_region_runtime.rs"]
mod dispatcher_runtime;
#[cfg(all(
    feature = "application_profile_test",
    not(feature = "ny_object_test"),
    not(feature = "native_application_test"),
    not(feature = "mixed_workspace_test"),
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
#[path = "x86_64/application_profile_runtime.rs"]
mod dispatcher_runtime;
#[cfg(all(
    feature = "mixed_workspace_test",
    not(feature = "ny_object_test"),
    not(feature = "native_application_test"),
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
#[cfg_attr(
    feature = "native_editor_workspace_test",
    path = "x86_64/native_editor_workspace_runtime.rs"
)]
#[cfg_attr(
    not(feature = "native_editor_workspace_test"),
    path = "x86_64/mixed_workspace_runtime.rs"
)]
mod dispatcher_runtime;
#[cfg(all(
    feature = "ny_object_test",
    not(feature = "native_application_test"),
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
#[path = "x86_64/ny_object_runtime.rs"]
mod dispatcher_runtime;
#[cfg(all(
    feature = "native_application_test",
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
#[cfg_attr(
    all(
        feature = "linux_loader_entry_test",
        not(feature = "source_mapping_execute_test")
    ),
    path = "x86_64/linux_loader_entry_runtime.rs"
)]
#[cfg_attr(
    all(
        feature = "source_mapping_execute_test",
        not(feature = "source_mapping_write_test")
    ),
    path = "x86_64/source_mapping_execute_runtime.rs"
)]
#[cfg_attr(
    feature = "source_mapping_write_test",
    path = "x86_64/source_mapping_write_runtime.rs"
)]
#[cfg_attr(
    feature = "darwin_application_test",
    path = "x86_64/darwin_application_profile.rs"
)]
#[cfg_attr(
    not(any(
        feature = "linux_loader_entry_test",
        feature = "darwin_application_test"
    )),
    path = "x86_64/native_application_runtime.rs"
)]
mod dispatcher_runtime;
#[cfg(all(
    feature = "display_vessel_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
mod display_vessel_test;
mod exceptions;
#[cfg(any(
    test,
    feature = "workspace_gpu_queue",
    feature = "darwin_discovery_test",
    feature = "native_enigma_store_test",
    feature = "native_program_test",
    feature = "native_manifest_test",
    all(
        feature = "linux_loader_entry_test",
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
    )
))]
mod fw_cfg;
mod idt;
#[cfg(all(
    feature = "input_wait_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
mod input_wait_test;
mod interrupts;
#[cfg(test)]
mod linux_application_calls;
#[cfg(any(test, feature = "linux_loader_entry_test"))]
mod linux_loader_plan;
#[cfg(feature = "linux_loader_entry_test")]
mod linux_loader_reply;
#[cfg(any(
    test,
    feature = "native_program_test",
    feature = "native_manifest_test",
    all(
        feature = "linux_loader_entry_test",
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
    )
))]
mod linux_loader_source;
#[cfg(any(
    feature = "linux_application_test",
    feature = "darwin_application_test"
))]
mod linux_syscall;
#[cfg(any(
    test,
    all(feature = "linux_tls_test", not(feature = "linux_loader_entry_test"))
))]
mod linux_tls_fixture;
mod mapping_plan;
#[cfg(all(
    any(feature = "owned_dispatcher_test", feature = "owned_workspace_test"),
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
#[cfg_attr(feature = "owned_workspace_test", allow(dead_code))]
mod owned_execution;
#[cfg(all(
    feature = "owned_dispatcher_test",
    not(feature = "application_profile_test"),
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
#[cfg(feature = "owned_source_test")]
#[path = "x86_64/owned_source_runtime.rs"]
mod owned_source_runtime;
#[cfg(any(
    test,
    all(feature = "owned_tls_test", not(feature = "owned_source_test"))
))]
mod owned_tls_fixture;
#[cfg(all(
    feature = "owned_dispatcher_test",
    not(feature = "application_profile_test"),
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
#[cfg(all(feature = "owned_tls_test", not(feature = "owned_source_test")))]
#[path = "x86_64/owned_tls_runtime.rs"]
mod owned_tls_runtime;
#[cfg(any(test, feature = "owned_workspace_test"))]
mod owned_workspace_fault;
#[cfg(all(
    not(feature = "native_manifest_test"),
    any(
        feature = "native_program_test",
        all(test, feature = "native_runtime_test")
    )
))]
mod program_clock;
#[cfg(any(feature = "native_program_test", feature = "native_manifest_test"))]
mod program_console;
#[cfg(any(feature = "native_program_test", feature = "native_manifest_test"))]
mod program_edition;
#[cfg(feature = "native_setup_bridge_test")]
mod program_renderer_scope;
#[cfg(all(
    feature = "native_setup_state_test",
    not(any(
        feature = "native_setup_completion_test",
        feature = "native_setup_bridge_test"
    ))
))]
mod program_setup_state;
#[cfg(any(test, feature = "owned_tls_test", feature = "linux_tls_test"))]
mod task_tls;
mod user_copy;
mod user_entry_plan;
#[cfg(any(
    test,
    all(
        feature = "memory_test",
        not(any(
            feature = "input_wait_test",
            feature = "supervised_renderer_test",
            feature = "semantic_surface_transport_test"
        ))
    )
))]
mod user_fault_gate;
#[cfg(all(
    feature = "memory_test",
    not(test),
    not(any(
        feature = "input_wait_test",
        feature = "supervised_renderer_test",
        feature = "semantic_surface_transport_test"
    ))
))]
mod user_mapping_test;
#[cfg(any(test, feature = "owned_workspace_cpu_test"))]
mod workspace_cpu;
#[cfg(all(
    feature = "memory_test",
    not(test),
    not(any(
        feature = "input_wait_test",
        feature = "supervised_renderer_test",
        feature = "semantic_surface_transport_test"
    ))
))]
global_asm!(
    include_str!("x86_64/user_mapping_entry.S"),
    options(att_syntax)
);
#[cfg(any(test, feature = "source_mapping_execute_test"))]
mod controlled_source_plan;
#[cfg(all(
    feature = "memory_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
mod memory_test;
#[cfg(any(test, feature = "owned_multi_region_test"))]
mod multi_region_plan;
#[cfg(any(test, feature = "ny_console_loader_test"))]
mod ny_console_load;
#[cfg(any(test, feature = "ny_planned_peer_test"))]
mod ny_peer_plan;
#[cfg(any(test, feature = "ny_vessel_test"))]
mod ny_vessel_layout;
// The launch profile a Windows program is placed under, and the relaunch
// selection that follows it. Named apart from ny_vessel_layout, which decides
// a console vessel's extents from its header: both arrived as "the layout",
// and they settle different questions.
#[cfg(any(test, feature = "ny_vessel_test"))]
mod ny_launch_profile;
#[cfg(any(test, feature = "ny_vessel_test"))]
#[path = "x86_64/ny_vessel_links.rs"]
mod ny_vessel_links;
#[cfg(all(feature = "ny_vessel_test", not(test)))]
#[path = "x86_64/ny_vessel_test.rs"]
mod ny_vessel_test;
mod owned_mapping;
#[cfg(all(
    feature = "memory_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
mod owned_mapping_test;
#[cfg(any(
    test,
    feature = "memory_test",
    feature = "owned_source_test",
    feature = "native_program_test",
    feature = "native_manifest_test"
))]
mod owned_source;
#[cfg(any(test, feature = "owned_source_test"))]
mod owned_source_plan;
mod paging;
#[cfg(any(
    test,
    feature = "memory_test",
    feature = "owned_dispatcher_test",
    feature = "owned_workspace_test"
))]
mod physical_access;
mod physical_window;
mod prepared_launch;
mod resident_plan;
#[cfg(any(
    test,
    all(
        feature = "memory_test",
        not(feature = "input_wait_test"),
        not(feature = "supervised_renderer_test"),
        not(feature = "semantic_surface_transport_test")
    )
))]
mod resident_probe;
#[cfg(all(
    feature = "rite_test",
    not(feature = "ny_vessel_test"),
    not(feature = "shell_vessel_test"),
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
mod rite_test;
#[cfg(any(
    feature = "workspace_dev",
    feature = "rite_test",
    feature = "ny_vessel_test",
    feature = "shell_vessel_test",
    feature = "input_wait_test",
    feature = "display_vessel_test",
    feature = "supervised_renderer_test",
    feature = "semantic_surface_transport_test"
))]
// One attribute for both, because two `cfg_attr`s naming the same `allow`
// apply it twice when both features are on, and clippy rejects that under
// `-D warnings` in the all-features build. Each of these fixtures uses part
// of this module and leaves another part unused -- the vessel reads session
// input but never touches the semantic surface.
#[cfg_attr(
    any(feature = "workspace_dev", feature = "ny_vessel_test"),
    allow(dead_code)
)]
mod rite_transport;
mod runtime_mapping;
#[cfg(any(test, feature = "linux_loader_entry_test"))]
mod runtime_source_mapping;
#[cfg(any(
    feature = "scheduler_test",
    feature = "supervision_test",
    feature = "shell_vessel_test",
    feature = "input_wait_test",
    feature = "supervised_renderer_test",
    feature = "semantic_surface_transport_test"
))]
#[cfg_attr(
    any(
        feature = "workspace_dev",
        feature = "dispatcher_test",
        feature = "shell_vessel_test",
        feature = "input_wait_test",
        feature = "supervised_renderer_test",
        feature = "semantic_surface_transport_test"
    ),
    allow(dead_code)
)]
mod scheduler_test;
#[cfg(all(feature = "semantic_surface_presentation_test", not(test)))]
mod semantic_surface_presentation_test;
#[cfg(all(
    feature = "semantic_surface_transport_test",
    not(feature = "semantic_surface_presentation_test"),
    not(test)
))]
mod semantic_surface_transport_test;
#[cfg(all(
    feature = "shell_vessel_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
mod shell_vessel_test;
#[cfg(all(
    feature = "supervised_renderer_test",
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
mod supervised_renderer_test;
#[cfg(all(
    feature = "supervision_test",
    not(feature = "shell_vessel_test"),
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
mod supervision_test;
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
#[cfg_attr(
    feature = "owned_workspace_test",
    path = "x86_64/owned_workspace_runtime.rs"
)]
mod workspace_runtime;

#[cfg(test)]
mod display_pci;

// Read-only base address and capability decode for one identified device
// function. Compiled for its host tests here; a driver selects it by feature.
// The probe calls part of this; the rest answers to the host tests.
#[cfg_attr(not(test), allow(dead_code))]
mod device_pci;

// Where a virtio function keeps its configuration structures, decoded from its
// vendor capabilities. Compiled for its host tests here.
// The probe calls part of this; the rest answers to the host tests.
#[cfg_attr(not(test), allow(dead_code))]
mod virtio_pci;

// The virtio device initialization handshake, driven over injected register
// access. Compiled for its host tests here.
// The probe calls part of this; the rest answers to the host tests.
#[cfg_attr(not(test), allow(dead_code))]
mod virtio_device;

// Measuring a region's extent, which writes to configuration space. Compiled
// for its host tests here.
// The probe calls part of this; the rest answers to the host tests.
#[cfg_attr(not(test), allow(dead_code))]
mod device_region;

// How this architecture reaches the bus: the selector and data ports.
#[cfg_attr(not(test), allow(dead_code))]
mod configuration_ports;

// Where the pieces have to agree: locating a virtio network function and
// checking its claims against its measured regions. Compiled for its host
// tests here.
// The probe calls part of this; the rest answers to the host tests.
#[cfg_attr(not(test), allow(dead_code))]
mod virtio_network;

// Reaching a device's registers through the identity map, bounded and
// volatile. Compiled for its host tests here.
#[cfg_attr(not(test), allow(dead_code))]
mod device_memory;

// What a split virtqueue occupies: sizes and alignments, away from any
// allocation. Compiled for its host tests here.
#[cfg_attr(not(test), allow(dead_code))]
mod virtqueue;
// Giving a device the addresses of a queue it may then write to. The probe
// calls part of this; the rest answers to the host tests.
#[cfg_attr(not(test), allow(dead_code))]
mod virtqueue_install;
// Filling the descriptor table and offering its entries: the first data this
// kernel puts where a device will read it.
#[cfg_attr(not(test), allow(dead_code))]
mod virtqueue_rings;
// Where a device is told that one of its queues has entries.
#[cfg_attr(not(test), allow(dead_code))]
mod virtqueue_notify;
// The sum every internet header carries.
#[cfg_attr(not(test), allow(dead_code))]
mod internet_checksum;
// Asking the segment for an address instead of assuming one.
#[cfg_attr(not(test), allow(dead_code))]
mod dynamic_address;
// Reading a file from a server, which is the first inbound data this kernel
// did not dictate the shape of.
#[cfg(any(test, feature = "virtio_network_probe"))]
#[cfg_attr(not(test), allow(dead_code))]
mod file_transfer;
// A device a network stack can speak to, rather than only the probe.
// Who holds an address on this segment.
#[cfg_attr(not(test), allow(dead_code))]
mod address_resolution;

// Who is where on this segment: the first thing above the device that keeps
// anything.
#[cfg_attr(not(test), allow(dead_code))]
mod neighbours;

// How long this host's address is granted for, and when to ask to keep it.
#[cfg_attr(any(test, feature = "virtio_network_probe"), allow(dead_code))]
mod the_lease;

// The rules an arrival is judged against.
#[cfg_attr(any(test, feature = "virtio_network_probe"), allow(dead_code))]
mod arrival_policy;

// The one arrival policy.
#[cfg_attr(feature = "virtio_network_probe", allow(dead_code))]
mod published_policy;

// One place where an arriving packet is accepted or refused.
//
// Dead in the virtio probe and in the test build: both leave out
// `internet_arrived`, the only caller of the gate itself. The decision half is
// still exercised there -- its own tests call `decide` directly.
#[cfg_attr(any(test, feature = "virtio_network_probe"), allow(dead_code))]
mod arrival_gate;

// Asking the segment who holds an address.
#[cfg_attr(any(test, feature = "virtio_network_probe"), allow(dead_code))]
mod ask_who_holds;

// Work the network needs doing again later, done from the idle loop.
//
// Out of the test build entirely: it reaches for the one packet table, whose
// accessor exists only outside tests, and there is nothing here that a host
// test could exercise without one.
#[cfg(not(test))]
#[cfg_attr(feature = "virtio_network_probe", allow(dead_code))]
mod periodic_attention;

// Reading something the timer interrupt is allowed to change.
#[cfg_attr(any(test, feature = "virtio_network_probe"), allow(dead_code))]
mod quiet_moment;

// The one table of packets waiting for an address.
#[cfg_attr(feature = "virtio_network_probe", allow(dead_code))]
mod published_waiting_packets;

// Packets held back until this kernel knows where to send them.
#[cfg_attr(feature = "virtio_network_probe", allow(dead_code))]
mod waiting_packets;

// Answering a ping. The probe does not deliver what arrives, so nothing in
// here is reached in that build.
#[cfg_attr(any(test, feature = "virtio_network_probe"), allow(dead_code))]
mod answer_echo;

// Answering when another host asks who holds our address. The probe does not
// deliver what arrives, so nothing in here is reached in that build.
#[cfg_attr(any(test, feature = "virtio_network_probe"), allow(dead_code))]
mod answer_resolution;

// What an interrupt handler needs to service the network device.
// The probe does not arm interrupts, so nothing in here is reached in that build.
#[cfg_attr(any(test, feature = "virtio_network_probe"), allow(dead_code))]
mod network_interrupt;

// How a function on the bus can be made to interrupt, if it can.
// As above: the probe reports the capability without acting on it.
#[cfg_attr(any(test, feature = "virtio_network_probe"), allow(dead_code))]
mod device_interrupts;

// Handing an arriving frame to whoever asked for that protocol.
#[cfg_attr(not(test), allow(dead_code))]
mod deliveries;

// The address this kernel was granted, rather than the one it assumed.
#[cfg_attr(not(test), allow(dead_code))]
mod own_address;

// Sending to a host by its protocol address.
#[cfg_attr(not(test), allow(dead_code))]
mod send_to_neighbour;

// Where the one neighbour table lives.
#[cfg_attr(not(test), allow(dead_code))]
mod published_neighbours;

// What an arriving frame says it is: the first thing above the device.
#[cfg_attr(not(test), allow(dead_code))]
mod ethernet_arrival;

#[cfg_attr(not(test), allow(dead_code))]
mod network_device;

// Where the opened device is kept, so something other than whoever opened it
// can reach it.
#[cfg_attr(not(test), allow(dead_code))]
mod published_network_device;
// The concrete common-configuration structure both the handshake and the
// device driver need, which belongs to neither of them.
#[cfg_attr(not(test), allow(dead_code))]
mod virtio_common;
// The IPv4 header, written and read.
#[cfg_attr(not(test), allow(dead_code))]
mod internet_header;
// A datagram with ports on it.
#[cfg_attr(not(test), allow(dead_code))]
mod internet_udp;
// An IPv4 packet that asks to be echoed.
#[cfg(any(test, feature = "virtio_network_probe"))]
#[cfg_attr(not(test), allow(dead_code))]
mod internet_echo;
// What a device reports it has finished with.
#[cfg_attr(not(test), allow(dead_code))]
mod virtqueue_used;
// The bytes handed to a network device to transmit.
#[cfg_attr(not(test), allow(dead_code))]
mod virtio_network_frame;

// The one place in this sequence that touches a device: port I/O for the
// preparation above, and a flat report the caller can write out.
#[cfg(any(test, feature = "virtio_network_probe"))]
mod virtio_network_probe;

#[cfg(all(feature = "virtio_network_probe", not(test)))]
#[allow(unused_imports)]
pub use virtio_network_probe::{probe as probe_virtio_network, virtio_network_report};

/// What a plain kernel saw when it brought a network device up.
///
/// Built only where something opens a device: a probe build stands the plain
/// opener down, because the probe owns the device in that build, and a report
/// nobody fills is a type pretending there is something to read.
///
/// Flat and `Copy`, like every other record this architecture reports: a
/// caller writes one line from it and does not have to reach into a device to
/// do it.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
#[derive(Clone, Copy)]
pub struct network_device_report {
    /// Whether a device was opened and can be spoken to.
    pub opened: bool,
    /// Empty when it opened, and otherwise the step that refused.
    pub refusal: &'static str,
    /// The address the device published for itself, when it opened.
    pub mac: [u8; 6],
    /// How many buffers it was given to receive into.
    pub buffers: u16,
    /// Whether the opened device was kept, so something else can reach it.
    ///
    /// Separate from `opened`, because they are different claims and the
    /// first version of this reported only the first. A device that opened
    /// and was then dropped reads exactly like one that was kept, right up
    /// until something tries to send.
    pub kept: bool,
}

/// Bring up the network device, if the bus has one.
///
/// The first thing in this kernel outside a proof to take frames from the
/// published allocator, which is what ADR 0327 made possible. A plain build
/// calls this; nothing has to be turned on for it.
///
/// The bus is read under ADR 0288's conditions -- one processor, interrupts
/// masked -- and the selector is read first and put back last, so this leaves
/// the latch as it found it.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn open_network_device() -> network_device_report {
    use configuration_ports::{ports, restore_selector, selector};
    use network_device::published_frames;

    let before = selector();
    let came = virtio_network::bring_up(&mut ports, &mut published_frames);
    // SAFETY: `before` is what the latch held on entry, read above.
    unsafe { restore_selector(before) };

    let seen = came.seen;
    let mac = came.device.as_ref().map_or([0; 6], |device| device.mac());
    let opened = came.device.is_some();
    // Kept where something other than this call can reach it. Published
    // before the report is written, so `kept` is what happened and not what
    // was intended.
    let kept = match came.device {
        Some(device) => published_network_device::publish(device),
        None => false,
    };
    network_device_report {
        opened,
        refusal: came.refusal,
        mac,
        buffers: seen.map_or(0, |seen| seen.buffers_offered),
        kept,
    }
}

/// What came of speaking to the device that was kept.
///
/// The point of this record is the first field. Everything else is detail
/// about a frame; `borrowed` is whether the device was still there to be
/// spoken to at all, which is the thing [`open_network_device`] cannot say.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
#[derive(Clone, Copy)]
pub struct network_speech_report {
    /// Whether the published device could be borrowed.
    pub borrowed: bool,
    /// Empty when it could, and otherwise why not.
    pub refusal: &'static str,
    /// Whether a frame was handed to the device to send.
    pub sent: bool,
    /// How many frames were handed over back to back.
    pub sends: u32,
    /// How many frames came back, over a receive queue of four buffers.
    ///
    /// More than four is the point: a queue that was never refilled could not
    /// report a fifth, whoever was sending.
    pub received: u32,
    /// How many reads of the used index those sends spent waiting for the
    /// frame buffer to come back.
    ///
    /// The guard's own account of itself. Zero means the device kept up and
    /// the wait cost nothing; anything else is a frame that would have been
    /// overwritten while the device was still reading it.
    pub waited: u32,
    /// Whether a *second* frame was, after the first had been answered.
    ///
    /// The second send is the one that exercises waiting for the device to
    /// give the frame buffer back, because the first never has to: there is
    /// nothing outstanding before it. A driver that sent once would leave that
    /// wait unexercised and call it supported.
    pub sent_again: bool,
    /// How many bytes the first frame held, and how many polls the whole
    /// drain took.
    pub bytes: usize,
    pub polls: u32,
    /// The hardware address of the host that was asked about, when it
    /// answered.
    ///
    /// What the question was for. The kernel could not report this before a
    /// frame could be read: the address is in the ARP body, which is where
    /// the protocol puts it, and the two places that read frames by hand both
    /// stopped at the Ethernet header or counted bytes into the body.
    pub learned: [u8; 6],
    /// Whether what came back is an answer to what was asked: addressed to
    /// this interface, carrying ARP, and an answer rather than a question.
    ///
    /// A byte count alone proves a frame arrived, which is not the same as
    /// the segment having answered. Anything at all would have satisfied it --
    /// a broadcast from somebody else would have done.
    pub answered: bool,
}

/// Ask the kept device a question, from somewhere that did not open it.
///
/// A device that was opened and then dropped reads exactly like one that was
/// kept. The difference only shows when something reaches for it later, which
/// is what this does: it borrows the published device, asks the segment who
/// holds the gateway's address, and reads the answer.
///
/// The question is ARP because it is the one question that needs nothing
/// agreed first -- no address of our own, no server, no protocol above the
/// frame. What is being proved is the borrow, not the protocol; the probe
/// proved the protocol.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn speak_to_network_device() -> network_speech_report {
    use network_device::network_device;
    use published_network_device::{borrow_named, with_network_device};
    use virtio_network_frame::{build, transmit_bytes};

    /// How long to wait for an answer.
    ///
    /// Measured, not guessed. This backend answers either on the first read of
    /// the used index or after some fourteen to eighteen thousand of them --
    /// bimodal, with nothing in between, across twenty runs. A budget of 4096
    /// looked generous and failed about a third of the time, always by running
    /// out rather than by being slow. This is three orders of magnitude above
    /// the worst observed.
    const most_polls: u32 = 1 << 24;

    /// How long to keep reading once answers have started arriving.
    ///
    /// Separate from the wait for the *first* answer, and much shorter. The
    /// first may take some eighteen thousand reads; once they are coming, the
    /// gap between them is far smaller, and waiting the full budget again
    /// after the last one took most of the fifteen seconds QEMU is given and
    /// occasionally all of it -- which is a check failing on its own patience
    /// rather than on anything the kernel did.
    const quiet_between: u32 = 1 << 20;

    /// How many frames to hand over back to back.
    ///
    /// Enough to be a burst rather than a queue: it is sixteen times the
    /// number that can be in flight, so most of these must wait for a slot,
    /// which is what the waiting figure is measuring. One send cannot exercise
    /// the wait at all, and two did not reproduce it.
    const sends_in_a_burst: u32 = 64;

    let spoken = with_network_device(|device: &mut network_device| {
        let mut asking = [0u8; transmit_bytes];
        let asking_after = [10, 0, 2, 2];
        // Record the question before it goes out. An answer to a question that
        // was never asked is refused, so this has to happen first -- and the
        // ordering is the guard, not a formality.
        let _ = published_neighbours::with_neighbours(|known| {
            known.ask(asking_after, quiet_moment::tick_now())
        });
        // The sender's protocol address, which used to be the constant
        // 10.0.2.15 and is now whatever was granted -- or all zeroes when
        // nothing has been, which is what a host with no address honestly is.
        let ours = own_address::address_or_unassigned();
        let Ok(length) = build(&mut asking, device.mac(), ours, asking_after) else {
            return (false, false, 0, 0, 0, 0, None);
        };
        if device.send(&asking[..length]).is_err() {
            return (false, false, 0, 0, 0, 0, None);
        }
        // Asked again at once, with nothing in between. This is the send that
        // has to wait for the frame buffer back, and the measured case: eight
        // back-to-back sends found the device holding every frame outstanding.
        // A receive poll between the two would hide it, by giving the device
        // all the time it needs without anybody having asked for it.
        let mut again = true;
        // The rest of the burst, back to back. One send cannot exercise the wait -- there
        // is nothing outstanding before it -- and two found the device always
        // finished. This is the shape the hazard was measured in.
        for _ in 1..sends_in_a_burst {
            if device.send(&asking[..length]).is_err() {
                again = false;
                break;
            }
        }
        let mut frame = [0u8; 1522];
        let mut seen = 0u32;
        let mut quiet = 0u32;
        let mut first = 0usize;
        let mut polls = 0u32;
        let mut learned = None;
        // Drain until the segment has been quiet. Patient for the first
        // answer and brisk after it, because those are two different waits:
        // one is the segment deciding to answer, and the other is the gap
        // between answers it has already decided to send.
        while quiet < if seen == 0 { most_polls } else { quiet_between } {
            polls += 1;
            match device.receive(&mut frame) {
                Ok(Some(read)) => {
                    if seen == 0 {
                        first = read;
                        learned = answers(&frame[..read], device.mac(), asking_after);
                        // Hand the answer to the table, which decides for
                        // itself whether to believe it.
                        if let Ok(seen) = ethernet_arrival::read(&frame[..read], device.mac())
                            && let Ok(said) = address_resolution::read(&frame[..read], &seen)
                        {
                            let _ =
                                published_neighbours::with_neighbours(|known| known.learn(&said));
                        }
                    }
                    seen += 1;
                    quiet = 0;
                }
                Ok(None) => quiet += 1,
                Err(_) => break,
            }
        }
        (true, again, device.waited(), seen, first, polls, learned)
    });
    match spoken {
        Ok((sent, sent_again, waited, received, bytes, polls, learned)) => network_speech_report {
            borrowed: true,
            refusal: "",
            sent,
            sends: sends_in_a_burst,
            received,
            waited,
            sent_again,
            bytes,
            polls,
            learned: learned.unwrap_or([0; 6]),
            answered: learned.is_some(),
        },
        Err(error) => network_speech_report {
            borrowed: false,
            refusal: borrow_named(error),
            sent: false,
            sends: 0,
            received: 0,
            waited: 0,
            sent_again: false,
            bytes: 0,
            polls: 0,
            learned: [0; 6],
            answered: false,
        },
    }
}

/// Whether a frame is an answer to the question that was asked.
///
/// Four things now, where it used to be three, and the fourth is the one that
/// only became askable once a frame could be read: that the host which
/// answered is **the host that was asked about**. Before this the check
/// confirmed an ARP reply addressed to us had arrived, and any reply from
/// anybody about anything would have satisfied it.
///
/// Read through the two readers rather than by indexing, so the question
/// "is this for me and what is it" is asked once, in the place that knows
/// where Ethernet keeps its fields.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn answers(frame: &[u8], mac: [u8; 6], asked_about: [u8; 4]) -> Option<[u8; 6]> {
    use address_resolution::{read as read_resolution, reply};
    use ethernet_arrival::{addressed, read as read_arrival};

    let Ok(seen) = read_arrival(frame, mac) else {
        return None;
    };
    // Addressed to this interface, so a broadcast somebody else sent does not
    // count -- and the reader tells broadcast from a group from a frame for
    // someone else, which a comparison against the address alone could not.
    if seen.to != addressed::to_us {
        return None;
    }
    let Ok(said) = read_resolution(frame, &seen) else {
        return None;
    };
    // An answer and not the question coming back, about the address that was
    // asked about. The sender's protocol address comes from the body, which
    // is where the protocol puts it.
    if said.operation != reply || said.sender_protocol != asked_about {
        return None;
    }
    // The answer itself: where to send to, for the host that was asked about.
    Some(said.sender_hardware)
}

/// What the kernel still knows once the call that learned it has returned.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_recall_report {
    pub borrowed: bool,
    pub refusal: &'static str,
    /// How many hosts are known, and the one that was asked about.
    pub known: usize,
    pub recalled: [u8; 6],
    pub found: bool,
    /// What happens when the same answer arrives unsolicited: the table is
    /// asked to believe it with no question outstanding. Reported because a
    /// refusal nothing observes is a refusal nobody knows is there.
    pub unsolicited_refusal: &'static str,
}

/// Whether a clock is running where the network stack can see it.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_clock_report {
    /// Whether a reading could be taken at all, and whether one taken during
    /// network bring-up -- before the timer was armed -- was correctly
    /// refused. The second is the control: a reader that always answers cannot
    /// tell "the clock stands at zero" from "there is no clock".
    pub reading_available: bool,
    pub refused_before_arming: bool,
    /// How many readings were refused and granted over the whole run. Counted
    /// rather than inferred: a refusal during bring-up is how the refusal path
    /// is known to be reachable rather than merely written.
    pub refusals: u32,
    pub grants: u32,
    /// The tick before and after waiting, and whether it moved.
    pub before: u64,
    pub after: u64,
    pub advanced: bool,
    /// How many times the tick was read while waiting for it to move. A large
    /// number next to a small advance is the clock being coarse, not stopped.
    pub reads: u32,

    /// How many ticks the timer is meant to deliver a second, from the divisor
    /// the kernel programmed. A tick is this coarse and no finer.
    pub ticks_a_second: u32,
}

/// Ask whether a clock is running.
///
/// Two things are owed a clock and neither can be built without this answer:
/// a lease that is never renewed and a held packet that never expires. The
/// coarse monotonic clock is advanced by the timer interrupt, and **every
/// caller in this kernel until now read it from inside an interrupt gate**,
/// where its exclusion contract is already met. The network stack is the first
/// that is not, so the question is not only "does it tick" but "can anything
/// out here read it".
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn ask_whether_a_clock_is_running() -> network_clock_report {
    // Generous, and bounded: if the clock is not running this is how long is
    // spent finding that out, and it has to fit inside the run's deadline.
    const most_reads: u32 = 1 << 22;

    let Some(before) = quiet_moment::tick_now() else {
        return network_clock_report {
            reading_available: false,
            refused_before_arming: quiet_moment::refusals() > 0,
            refusals: quiet_moment::refusals(),
            grants: quiet_moment::grants(),
            before: 0,
            after: 0,
            advanced: false,
            reads: 0,
            ticks_a_second: interrupts::ticks_a_second(),
        };
    };
    let mut after = before;
    let mut reads = 0;
    while after == before && reads < most_reads {
        reads += 1;
        after = quiet_moment::tick_now().unwrap_or(after);
        core::hint::spin_loop();
    }
    network_clock_report {
        reading_available: true,
        refused_before_arming: quiet_moment::refusals() > 0,
        refusals: quiet_moment::refusals(),
        grants: quiet_moment::grants(),
        before,
        after,
        advanced: after > before,
        reads,
        ticks_a_second: interrupts::ticks_a_second(),
    }
}

/// One pass of the idle loop's attention to the network.
///
/// Called from the shell's idle loop, which wakes on every timer tick. Cheap,
/// and usually declines: the cost of a pass that does nothing is one clock
/// reading. Returns whether a round of work actually ran.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn attend_to_the_network() -> bool {
    periodic_attention::attend()
}

/// What the idle loop's attention has amounted to.
///
/// Only the idle probe reads this. The counting behind it is unconditional, so
/// that the shipped image and the probe image run the same loop doing the same
/// work -- only the reporting is gated.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_attention_report {
    pub rounds: u32,
    pub declined: u32,
    pub unreadable: u32,
    pub given_up_on: u32,
    pub interval: u64,
    /// How many questions were asked a second or later time, and how many
    /// times the one outstanding has been asked in all.
    pub asked_again: u32,
    pub asked_times: u8,
    pub ask_again_after: u64,
    pub asks_at_most: u8,
    /// How many renewals went out, and how many could not. A refusal here is
    /// not a failure of the lease: the commonest one is not yet knowing the
    /// server's hardware address, which asking fixes.
    pub renewals_sent: u32,
    pub renewals_refused: u32,
    /// What the server granted, and whether the moment to renew is knowable.
    /// It is NOT, after a boot: the lease is taken before the timer is armed,
    /// so there is no reading to time it from.
    pub lease_seconds: u32,
    pub renewal_moment_known: bool,
    /// How many frames attention took off the wire, and how many a handler
    /// acted on. Zero of the first means nothing is listening, which is what
    /// this host did after boot until now.
    pub frames_read: u32,
    pub frames_acted_on: u32,
    /// How many resolution answers arrived in all, and how many packets went
    /// out because one did. The second is the payoff: a held packet SENT
    /// rather than given up on.
    pub answers_heard: u32,
    pub sent_after_waiting: u32,
    /// How many questions are outstanding. More than one is the point: a
    /// single slot meant an answer about one address cancelled the retry of
    /// every other.
    pub questions_outstanding: u32,
    /// What the gate let through and what it turned away, by reason. A packet
    /// this host ignores and one it never received looked alike until these
    /// existed.
    pub gate_accepted: u32,
    pub gate_turned_away: u32,
    pub turned_away_elsewhere: u32,
    pub turned_away_protocol: u32,
    pub turned_away_port: u32,
    /// Datagrams delivered, and leases re-recorded from one. The second is the
    /// gap 0350 named: a UDP arrival was read, counted and dropped.
    pub datagrams: u32,
    pub leases_reread: u32,
    /// The policy in force, and what it decided. With a policy ahead of the
    /// capability checks, a packet the rules refuse never reaches them -- so
    /// `turned_away_protocol` and `turned_away_port` going to zero is the
    /// policy working, not the checks failing.
    pub policy_rules: u32,
    pub policy_default_refuses: bool,
    pub allowed_by_rule: u32,
    pub refused_by_rule: u32,
    pub refused_by_default: u32,
}

/// What the idle loop's attention has amounted to so far.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn what_attention_has_done() -> network_attention_report {
    network_attention_report {
        rounds: periodic_attention::rounds_run(),
        declined: periodic_attention::passes_declined(),
        unreadable: periodic_attention::passes_unreadable(),
        given_up_on: periodic_attention::packets_given_up_on(),
        interval: periodic_attention::interval(),
        asked_again: periodic_attention::questions_asked_again(),
        asked_times: published_neighbours::with_neighbours(|known| known.asked_times())
            .unwrap_or_default(),
        ask_again_after: neighbours::ask_again_after,
        asks_at_most: neighbours::asks_at_most,
        renewals_sent: periodic_attention::renewals_sent(),
        renewals_refused: periodic_attention::renewals_refused_count(),
        lease_seconds: the_lease::seconds(),
        renewal_moment_known: the_lease::moment_is_known(),
        frames_read: periodic_attention::frames_taken(),
        frames_acted_on: periodic_attention::frames_handled(),
        answers_heard: resolution_arrivals.load(core::sync::atomic::Ordering::Relaxed),
        sent_after_waiting: sent_after_waiting.load(core::sync::atomic::Ordering::Relaxed),
        questions_outstanding: published_neighbours::with_neighbours(|known| {
            known.questions_outstanding() as u32
        })
        .unwrap_or_default(),
        gate_accepted: arrival_gate::accepted(),
        gate_turned_away: arrival_gate::turned_away(),
        turned_away_elsewhere: arrival_gate::turned_away_as_elsewhere(),
        turned_away_protocol: arrival_gate::turned_away_by_protocol(),
        turned_away_port: arrival_gate::turned_away_by_port(),
        datagrams: datagram_arrivals.load(core::sync::atomic::Ordering::Relaxed),
        leases_reread: leases_reread.load(core::sync::atomic::Ordering::Relaxed),
        policy_rules: published_policy::with_policy(|rules| rules.held() as u32)
            .unwrap_or_default(),
        policy_default_refuses: published_policy::with_policy(|rules| {
            rules.default_is() == arrival_policy::verdict::refuse
        })
        .unwrap_or_default(),
        allowed_by_rule: arrival_policy::allowed_by_rule(),
        refused_by_rule: arrival_policy::refused_by_rule(),
        refused_by_default: arrival_policy::refused_by_the_default(),
    }
}

/// What came of asking the segment a question and listening for the answer.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_question_report {
    /// Whether the question went out, and what it was about.
    pub asked: bool,
    pub why_unasked: &'static str,
    /// How many frames came back, and whether any was an answer naming the
    /// address asked about.
    pub frames: u32,
    pub answered: bool,
    pub holder_matches_what_we_knew: bool,
    /// How many reads of the used index went by waiting.
    pub polls: u32,
}

/// Ask every station on the segment who holds an address, and listen.
///
/// The question sent for a held packet goes to an address nothing on this
/// segment holds, so it is a question into silence: it proves a frame left,
/// and nothing about whether the frame is a question anybody can read.
///
/// This asks about the gateway, which something does hold. **An answer coming
/// back is the only evidence that what was sent is a well-formed question** --
/// our own reader agreeing with our own writer proves that the two agree, not
/// that either is right.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn ask_the_segment_and_listen() -> network_question_report {
    use address_resolution::{read as read_resolution, reply};
    use ethernet_arrival::read as read_arrival;

    const most_polls: u32 = 1 << 21;

    let gateway = [10, 0, 2, 2];
    // What the table already holds for it, to compare an answer against. Read
    // before asking, so the comparison is against what was known beforehand.
    let knew = published_neighbours::with_neighbours(|known| known.look_up(gateway))
        .ok()
        .flatten();

    let asked = ask_who_holds::ask(gateway);
    count_a_question(asked);
    let report_asked = asked.is_ok();

    let mut frames = 0;
    let mut answered = false;
    let mut holder_matches = false;
    let mut polls = 0;
    if report_asked {
        while frames == 0 && polls < most_polls {
            polls += 1;
            // Read under the borrow, dispatch outside it: the frame is copied
            // out by `receive`, so nothing is left holding the device.
            let got = published_network_device::with_network_device(|device| {
                let mut frame = [0u8; 1522];
                match device.receive(&mut frame) {
                    Ok(Some(read)) => Some((frame, read)),
                    _ => None,
                }
            });
            if let Ok(Some((frame, read))) = got {
                frames += 1;
                let mac = published_network_device::with_network_device(|device| device.mac())
                    .unwrap_or_default();
                if let Ok(seen) = read_arrival(&frame[..read], mac)
                    && let Ok(said) = read_resolution(&frame[..read], &seen)
                    && said.operation == reply
                    && said.sender_protocol == gateway
                {
                    answered = true;
                    holder_matches = knew == Some(said.sender_hardware);
                }
            }
            core::hint::spin_loop();
        }
    }

    network_question_report {
        asked: report_asked,
        why_unasked: why_a_question_did_not_go_out(),
        frames,
        answered,
        holder_matches_what_we_knew: holder_matches,
        polls,
    }
}

/// One rule, as somebody outside `arch` can see it.
///
/// A shape of its own rather than the policy's own type, because the policy's
/// is reached through a borrow and this is a copy taken while that borrow is
/// held. Handing out the internal type would mean handing out something whose
/// lifetime is the borrow's, and the shell holds what it reads for as long as
/// it takes to print it.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
#[derive(Clone, Copy)]
pub struct firewall_rule {
    pub allows: bool,
    /// `None` is any, and is **not** a protocol number nobody uses: there is
    /// no spare value in that field, so a sentinel would be a rule about
    /// whatever protocol got picked.
    pub protocol: Option<u8>,
    pub to_port: Option<u16>,
    pub from: Option<([u8; 4], [u8; 4])>,
}

/// What the policy currently is.
///
/// Copies the rules out under the borrow and hands back how many. Anything
/// past `rules_at_once` cannot exist, so a caller sizing its array by that
/// constant cannot be given more than it asked for.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn firewall_rules(into: &mut [firewall_rule; arrival_policy::rules_at_once]) -> usize {
    published_policy::with_policy(|rules| {
        let mut taken = 0;
        for at in 0..rules.held() {
            let Some(held) = rules.rule_at(at) else {
                continue;
            };
            into[taken] = firewall_rule {
                allows: held.does == arrival_policy::verdict::allow,
                protocol: held.to.protocol,
                to_port: held.to.to_port,
                from: held.to.from,
            };
            taken += 1;
        }
        taken
    })
    .unwrap_or_default()
}

/// Whether what no rule matches is refused.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn firewall_default_refuses() -> bool {
    published_policy::with_policy(|rules| rules.default_is() == arrival_policy::verdict::refuse)
        .unwrap_or(true)
}

/// Add a rule at the end. `false` when there is no room, or the policy is held.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn firewall_add(
    allows: bool,
    protocol: Option<u8>,
    to_port: Option<u16>,
    from: Option<([u8; 4], [u8; 4])>,
) -> bool {
    published_policy::with_policy(|rules| {
        rules.add(
            if allows {
                arrival_policy::verdict::allow
            } else {
                arrival_policy::verdict::refuse
            },
            arrival_policy::matching {
                protocol,
                to_port,
                from,
            },
        )
    })
    .unwrap_or(false)
}

/// Set what happens to what no rule matches.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn firewall_set_default(refuses: bool) -> bool {
    published_policy::with_policy(|rules| {
        rules.otherwise_do(if refuses {
            arrival_policy::verdict::refuse
        } else {
            arrival_policy::verdict::allow
        });
    })
    .is_ok()
}

/// Take the last rule back off.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn firewall_forget_last() -> bool {
    published_policy::with_policy(|rules| rules.forget_the_last()).unwrap_or(false)
}

/// How many rules there is room for.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub const fn firewall_room() -> usize {
    arrival_policy::rules_at_once
}

/// What policy this host opened with.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_policy_report {
    /// How many rules were set, and how many were asked for.
    pub rules_asked_for: u32,
    pub rules_held: u32,
    /// What happens to a packet no rule matches.
    pub default_refuses: bool,
    /// Whether the policy could be reached at all.
    pub readable: bool,
}

/// Set the rules this host starts with.
///
/// # Why there are any
///
/// An empty policy refuses everything, which is the right default and the
/// wrong behaviour: with no rules this host answers nothing and cannot renew
/// its own lease. So a policy has to be set, and setting one is a decision
/// about what this host is for.
///
/// These are the narrowest rules that keep what the previous records measured
/// working, and no wider:
///
/// 1. Control messages from this segment. Narrower than what came before --
///    the gate used to answer a ping from anywhere -- because a rule naming a
///    source is the one thing a policy can say that the gate's own checks
///    never could.
/// 2. Datagrams to the address server's port, from anywhere. From anywhere
///    because a lease may be offered before this host knows what segment it is
///    on, and a rule that assumed otherwise would refuse the message that
///    tells it.
///
/// Everything else falls to the default, which refuses.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn set_the_opening_policy() -> network_policy_report {
    use arrival_policy::{matching, verdict};

    let mut report = network_policy_report {
        rules_asked_for: 2,
        rules_held: 0,
        default_refuses: false,
        readable: false,
    };

    let set = published_policy::with_policy(|rules| {
        rules.otherwise_do(verdict::refuse);
        let control = rules.add(
            verdict::allow,
            matching {
                protocol: Some(1),
                from: Some(([10, 0, 2, 0], [255, 255, 255, 0])),
                ..matching::anything()
            },
        );
        let lease = rules.add(
            verdict::allow,
            matching {
                protocol: Some(17),
                to_port: Some(dynamic_address::client_port),
                ..matching::anything()
            },
        );
        (
            control && lease,
            rules.held() as u32,
            rules.default_is() == verdict::refuse,
        )
    });

    if let Ok((both, held, refuses)) = set {
        report.readable = true;
        report.rules_held = held;
        report.default_refuses = refuses;
        if !both {
            // A rule that would not fit. Reported rather than ignored: the
            // policy in force is then not the one anybody set.
            report.rules_held = held;
        }
    }
    report
}

/// What came of asking to keep this host's address.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_renewal_report {
    /// What the server granted, and whether it said at all.
    pub lease_seconds: u32,
    pub lease_named: bool,
    /// When the renewal is due, if that is knowable, and why not if it is not.
    pub moment_is_known: bool,
    pub moment: u64,
    /// Whether the request went out, where to, and what stopped it.
    pub asked: bool,
    pub to_a_known_server: bool,
    pub refusal: &'static str,
    /// Whether the server acknowledged it, and what lease it granted this time.
    pub acknowledged: bool,
    pub granted_again_for: u32,
    pub polls: u32,
    /// How many renewals this host has asked for in all.
    pub renewals: u32,
}

/// How many frames one round of attention will take off the wire.
///
/// Bounded, and small. The idle loop is what wakes the shell, answers the
/// timer and runs everything else periodic; a round that drained until the
/// wire went quiet would hand a busy segment the power to stop it. Eight is
/// what the boot probe reads, so a round can clear a burst without ever
/// promising to clear all of one.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
const frames_a_round: u32 = 8;

/// Take what has arrived off the wire and act on it.
///
/// # What was not here
///
/// `resolution_arrived` -- which learns an address, releases any packet that
/// was waiting for it, and answers a question put to this host -- was
/// registered **only into the table that `deliver_what_arrives` builds on its
/// own stack**, and that probe runs once at boot and returns. Nothing read a
/// frame after it.
///
/// So once this host settled into the shell it answered nothing. A question
/// about its address went unanswered, which is to say **the host was not
/// reachable**: a station that cannot say "I hold this address" cannot be sent
/// anything. The retry built in [ADR 0348] asked four times into a silence
/// nothing was listening to, and the acknowledgement to a renewal was never
/// read either.
///
/// Read under the device's borrow and dispatch outside it, the rule every
/// other reader here follows: `receive` copies the frame out, so there is
/// nothing left to hold, and the handlers below take the device themselves.
///
/// [ADR 0348]: ../../../docs/adr/0348-asking-again.md
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn take_what_arrived() -> (u32, u32) {
    use deliveries::{deliveries as delivery_table, delivery};
    use ethernet_arrival::{address_resolution as carries_resolution, internet};
    use published_network_device::with_network_device;

    let Ok(mac) = with_network_device(|device| device.mac()) else {
        return (0, 0);
    };
    // Built fresh each round rather than kept: a table of two function
    // pointers costs less to build than a borrow flag costs to get right, and
    // this way there is no state between rounds to go stale.
    let mut table = delivery_table::new();
    if table
        .register(carries_resolution, resolution_arrived)
        .is_err()
        || table.register(internet, internet_arrived).is_err()
    {
        return (0, 0);
    }

    let mut frame = [0u8; 1522];
    let mut read = 0;
    let mut acted_on = 0;
    while read < frames_a_round {
        let bytes = match with_network_device(|device| device.receive(&mut frame)) {
            Ok(Ok(Some(bytes))) => bytes,
            // Nothing waiting. Not an error, and the reason this returns
            // instead of polling: the loop has other things to do and the
            // next round is 250 ms away.
            Ok(Ok(None)) => break,
            _ => break,
        };
        read += 1;
        if let delivery::delivered(_) = table.deliver(&frame[..bytes], mac) {
            acted_on += 1;
        }
    }
    (read, acted_on)
}

/// Send a renewal and do not wait for the answer.
///
/// What the idle loop uses. Waiting for a reply there would stop the loop that
/// everything else depends on for as long as the server stayed quiet, and the
/// answer is not needed to have asked: an acknowledgement will be read by
/// whatever reads arrivals, and if none comes the lease is still due and the
/// next round asks again.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn send_a_renewal() -> Result<(), &'static str> {
    use dynamic_address::{client_port, renewal_bytes, renewal_request, server_port};

    let (Some(ours), Some(server)) = (own_address::address(), own_address::server()) else {
        return Err("no_address_of_ours");
    };
    let Ok(mac) = published_network_device::with_network_device(|device| device.mac()) else {
        return Err("no_device");
    };
    let Ok(Some(to)) = published_neighbours::with_neighbours(|known| known.look_up(server)) else {
        // The server's hardware address is not known. Ask, and let the retry
        // built for held packets carry it: the lease is still due, so the next
        // round comes back here.
        count_a_question(ask_who_holds::ask(server));
        return Err("server_address_unknown");
    };
    let mut message = [0u8; renewal_bytes];
    if renewal_request(&mut message, mac, 0x4b45_4550, ours).is_err() {
        return Err("request_refused");
    }
    datagram_to(&message, to, ours, server, client_port, server_port)?;
    the_lease::asked_to_keep();
    Ok(())
}

/// Ask the server to let this host keep its address.
///
/// # What a run can and cannot show
///
/// The segment grants a lease measured in **hours** and a smoke run lives for
/// about a second and a half, so **no run in this repository can reach the
/// moment a renewal falls due**. That part is arithmetic, tested at every
/// boundary in `the_lease`, and this says so rather than implying otherwise.
///
/// What a run can show is the other half, and it is the half that could
/// silently be wrong: whether the message this host would send at that moment
/// is one the server accepts. A renewal differs from a claim in four ways, and
/// a server will often answer a claim-shaped message anyway -- so the only
/// evidence is sending the renewal and being acknowledged.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn ask_to_keep_the_address() -> network_renewal_report {
    use dynamic_address::{
        address_named, client_port, read_acknowledgement, renewal_bytes, renewal_request,
        reply_bytes, server_port,
    };

    let mut report = network_renewal_report {
        lease_seconds: the_lease::seconds(),
        lease_named: the_lease::seconds() != 0,
        moment_is_known: the_lease::moment_is_known(),
        moment: the_lease::moment().unwrap_or_default(),
        asked: false,
        to_a_known_server: false,
        refusal: "none",
        acknowledged: false,
        granted_again_for: 0,
        polls: 0,
        renewals: the_lease::renewals(),
    };

    let (Some(ours), Some(server)) = (own_address::address(), own_address::server()) else {
        report.refusal = "no_address_of_ours";
        return report;
    };
    let mac = match published_network_device::with_network_device(|device| device.mac()) {
        Ok(mac) => mac,
        Err(_) => {
            report.refusal = "no_device";
            return report;
        }
    };

    // The server's hardware address. A renewing client sends to the server it
    // already knows -- and if it does not know it, the question goes out and
    // the retry built for held packets takes it from there.
    let Ok(Some(to)) = published_neighbours::with_neighbours(|known| known.look_up(server)) else {
        count_a_question(ask_who_holds::ask(server));
        report.refusal = "server_address_unknown";
        return report;
    };
    report.to_a_known_server = true;

    let identity = 0x4b45_4550;
    let mut message = [0u8; renewal_bytes];
    if renewal_request(&mut message, mac, identity, ours).is_err() {
        report.refusal = "request_refused";
        return report;
    }
    if let Err(why) = datagram_to(&message, to, ours, server, client_port, server_port) {
        report.refusal = why;
        return report;
    }
    report.asked = true;
    the_lease::asked_to_keep();
    report.renewals = the_lease::renewals();

    let mut reply = [0u8; reply_bytes];
    let Some((length, polls)) = awaits_datagram(mac, client_port, &mut reply, 2_097_152) else {
        report.refusal = "nothing_answered";
        return report;
    };
    report.polls = polls;
    match read_acknowledgement(&reply[..length], mac, identity, ours) {
        Ok(again) => {
            report.acknowledged = true;
            report.granted_again_for = again.lease_seconds.unwrap_or_default();
            // A renewal that grants a different lease replaces the old one,
            // timed from now rather than from when the first was taken.
            the_lease::granted(again.lease_seconds, quiet_moment::tick_now());
        }
        Err(error) => report.refusal = address_named(error),
    }
    report
}

/// How many questions have gone out, and how many could not.
#[cfg(not(test))]
#[cfg_attr(feature = "virtio_network_probe", allow(dead_code))]
static questions_asked: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(not(test))]
#[cfg_attr(feature = "virtio_network_probe", allow(dead_code))]
static questions_unasked: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// Why the last question that could not go out could not.
///
/// A name and not a count, because "a question did not go out" is not
/// actionable and "no_address_of_ours" is: it says the asking path is sound and
/// the host has no address yet, which is a different problem entirely.
#[cfg(not(test))]
#[cfg_attr(feature = "virtio_network_probe", allow(dead_code))]
static last_question_refusal: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);

/// Count a question going out, and keep why one did not.
#[cfg(not(test))]
pub(super) fn count_a_question(asked: Result<usize, ask_who_holds::unasked>) {
    use core::sync::atomic::Ordering;
    match asked {
        Ok(_) => {
            questions_asked.fetch_add(1, Ordering::Relaxed);
        }
        Err(why) => {
            questions_unasked.fetch_add(1, Ordering::Relaxed);
            last_question_refusal.store(
                match why {
                    ask_who_holds::unasked::no_device => 1,
                    ask_who_holds::unasked::device_refused => 2,
                    ask_who_holds::unasked::no_address_of_ours => 3,
                },
                Ordering::Relaxed,
            );
        }
    }
}

/// What the last refusal to ask was called, or `"none"`.
#[cfg(not(test))]
#[cfg_attr(feature = "virtio_network_probe", allow(dead_code))]
pub(super) fn why_a_question_did_not_go_out() -> &'static str {
    match last_question_refusal.load(core::sync::atomic::Ordering::Relaxed) {
        1 => ask_who_holds::unasked_named(ask_who_holds::unasked::no_device),
        2 => ask_who_holds::unasked_named(ask_who_holds::unasked::device_refused),
        3 => ask_who_holds::unasked_named(ask_who_holds::unasked::no_address_of_ours),
        _ => "none",
    }
}

/// Hold one packet for a stranger, with a readable clock, for the idle loop to
/// find.
///
/// Without this the probe shows a loop that runs on time and does nothing: the
/// boot-time sweep has already taken the only packet with a measurable age, and
/// the one left over has none by design. **A periodic sweep that never sweeps
/// anything is not a demonstration**, so this leaves it something to find.
///
/// It goes through the ordinary `send_to`: the address is unknown, so the
/// payload is held, and the tick it is held at is real.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn hold_one_for_the_idle_loop() -> bool {
    let stranger = [10, 0, 2, 202];
    let offered = send_to_neighbour::send_to(stranger, 0x0800, b"for the idle loop to give up on");
    matches!(offered, Err(send_to_neighbour::unsent::address_unknown))
}

/// What a battery of made-up arrivals did at the gate.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_gate_report {
    /// How many cases ran, and how many ended as the case expected.
    pub cases: u32,
    pub as_expected: u32,
    /// Each case by name, so a failure says which one.
    pub echo_for_us: bool,
    pub datagram_on_our_port: bool,
    pub addressed_elsewhere: bool,
    pub protocol_unhandled: bool,
    pub port_unhandled: bool,
    pub not_a_packet: bool,
    /// A rule that actively refused something, as against the default refusing
    /// what no rule mentions. Different answers, counted apart.
    pub refused_by_a_rule: bool,
    /// What the gate counted while the battery ran. A battery that changed no
    /// counter did not reach the gate at all.
    pub accepted_moved: u32,
    pub refused_moved: u32,
}

/// Hand this kernel a frame as though it had arrived, and see what becomes of it.
///
/// # What is faked, and what is not
///
/// **Only `receive`.** The frame goes into the same delivery table the idle
/// loop builds, through the same ethernet reader, the same gate and the same
/// handlers. The device never touched it, so this says nothing about whether
/// such a frame would be *delivered by the device* -- and that is the whole of
/// what it does not say.
///
/// # Why this exists
///
/// [ADR 0351](../../../docs/adr/0351-the-gate-an-arrival-passes.md) measured a
/// gate that always said yes and got a run identical to the real one, field
/// for field: on a restricted segment **nothing refusable ever arrives**. A
/// policy written against such a segment would be tested by its own unit tests
/// and by nothing a run can see. This is the tool that was missing, and it is
/// a tool rather than a feature: no shipped image builds it.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn hand_over_a_frame(frame: &[u8], mac: [u8; 6]) -> deliveries::delivery {
    use deliveries::deliveries as delivery_table;
    use ethernet_arrival::{address_resolution as carries_resolution, internet};

    let mut table = delivery_table::new();
    if table
        .register(carries_resolution, resolution_arrived)
        .is_err()
        || table.register(internet, internet_arrived).is_err()
    {
        return deliveries::delivery::unreadable;
    }
    table.deliver(frame, mac)
}

/// Put one made-up packet in front of the gate and say whether it got through.
///
/// `delivered` means a handler took it, which for an internet frame means the
/// gate allowed it: the handler returns without calling one when it does not.
/// So "did a handler act" is not the same as "was it accepted", and the gate's
/// own counters are read around each case to tell the two apart.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn offer_to_the_gate(
    mac: [u8; 6],
    to: [u8; 4],
    protocol: u8,
    payload: &[u8],
    well_formed: bool,
) -> bool {
    use send_to_neighbour::frame_to;

    // FROM somewhere else, which is what an arrival is. Built from this host's
    // own address at first, and the echo case then answered itself: the reply
    // went to an address needing resolution, held a packet, and the sweep
    // gave up on it -- one more `given_up_on` than the run had any business
    // showing. An injected frame has to look like it came from another host.
    let from = [10, 0, 2, 2];
    let mut packet = [0u8; 128];
    let packet_bytes = if well_formed {
        let Ok(header_bytes) =
            internet_header::write(&mut packet, from, to, protocol, payload.len(), 0x4e49)
        else {
            return false;
        };
        packet[header_bytes..header_bytes + payload.len()].copy_from_slice(payload);
        header_bytes + payload.len()
    } else {
        // Too short to be a packet at all, which is its own refusal.
        packet[..3].copy_from_slice(&[0x45, 0, 0]);
        3
    };

    let was = arrival_gate::accepted();
    let mut frame = [0u8; 160];
    let Ok(frame_bytes) = frame_to(
        &mut frame,
        mac,
        [0x52, 0x55, 0x00, 0x00, 0x00, 0x01],
        ethernet_arrival::internet,
        &packet[..packet_bytes],
    ) else {
        return false;
    };
    let _ = hand_over_a_frame(&frame[..frame_bytes], mac);
    arrival_gate::accepted() > was
}

/// Run every verdict the gate can reach past it, and check each one.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn test_the_gate() -> network_gate_report {
    let ours = own_address::address_or_unassigned();
    let elsewhere = [10, 0, 2, 99];
    let accepted_before = arrival_gate::accepted();
    let refused_before = arrival_gate::turned_away();

    let Ok(mac) = published_network_device::with_network_device(|device| device.mac()) else {
        return network_gate_report {
            cases: 0,
            as_expected: 0,
            echo_for_us: false,
            datagram_on_our_port: false,
            addressed_elsewhere: false,
            protocol_unhandled: false,
            port_unhandled: false,
            not_a_packet: false,
            refused_by_a_rule: false,
            accepted_moved: 0,
            refused_moved: 0,
        };
    };

    // An echo request to this host: allowed, and the one case that also sends
    // something back.
    let mut echo = [0u8; 12];
    echo[0] = 8;
    let echo_sum = control_sum(&echo);
    echo[2..4].copy_from_slice(&echo_sum.to_be_bytes());
    let echo_for_us = offer_to_the_gate(mac, ours, 1, &echo, true);

    // A datagram on the port this host answers: allowed. Its body is not a
    // readable address reply, so nothing is re-recorded from it -- the gate is
    // what is under test here, not the consumer.
    let mut datagram = [0u8; 16];
    datagram[..2].copy_from_slice(&67u16.to_be_bytes());
    datagram[2..4].copy_from_slice(&dynamic_address::client_port.to_be_bytes());
    let datagram_on_our_port = offer_to_the_gate(mac, ours, 17, &datagram, true);

    // And the refusals, each of which a run on this segment has never once
    // produced on its own.
    let addressed_elsewhere = !offer_to_the_gate(mac, elsewhere, 1, &echo, true);
    let protocol_unhandled = !offer_to_the_gate(mac, ours, 6, &[0u8; 20], true);
    let mut wrong_port = [0u8; 16];
    wrong_port[..2].copy_from_slice(&1234u16.to_be_bytes());
    wrong_port[2..4].copy_from_slice(&9999u16.to_be_bytes());
    let port_unhandled = !offer_to_the_gate(mac, ours, 17, &wrong_port, true);
    let not_a_packet = !offer_to_the_gate(mac, ours, 1, &echo, false);

    // And the one case only a policy can produce: a rule that actively refuses
    // something, as against the default refusing what no rule mentions. The
    // two are different answers and are counted apart, so a run where no rule
    // ever fires cannot pass for one where the rules work.
    //
    // The rule goes on the end and is taken off again, leaving the policy as
    // it was found. It fires despite the allow rules sitting ahead of it
    // because none of them matches this port -- first MATCH wins, not first
    // rule.
    // A name of its own. Called `refused_before` at first, which SHADOWED the
    // gate's own baseline above and left `refused_moved` measured against the
    // policy's counter instead of the gate's.
    let rule_refusals_before = arrival_policy::refused_by_rule();
    let installed = published_policy::with_policy(|rules| {
        rules.add(
            arrival_policy::verdict::refuse,
            arrival_policy::matching {
                protocol: Some(17),
                to_port: Some(9999),
                ..arrival_policy::matching::anything()
            },
        )
    })
    .unwrap_or(false);
    let refused_by_a_rule = if installed {
        let turned_away = !offer_to_the_gate(mac, ours, 17, &wrong_port, true);
        let fired = arrival_policy::refused_by_rule() > rule_refusals_before;
        let _ = published_policy::with_policy(|rules| rules.forget_the_last());
        turned_away && fired
    } else {
        false
    };

    let cases = [
        echo_for_us,
        datagram_on_our_port,
        addressed_elsewhere,
        protocol_unhandled,
        port_unhandled,
        not_a_packet,
        refused_by_a_rule,
    ];
    network_gate_report {
        cases: cases.len() as u32,
        as_expected: cases.iter().filter(|held| **held).count() as u32,
        echo_for_us,
        datagram_on_our_port,
        addressed_elsewhere,
        protocol_unhandled,
        port_unhandled,
        not_a_packet,
        refused_by_a_rule,
        accepted_moved: arrival_gate::accepted().saturating_sub(accepted_before),
        refused_moved: arrival_gate::turned_away().saturating_sub(refused_before),
    }
}

/// The checksum a control message carries over itself.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn control_sum(message: &[u8]) -> u16 {
    let mut total: u32 = 0;
    for pair in message.chunks(2) {
        let half = match pair {
            [high, low] => u16::from_be_bytes([*high, *low]),
            [high] => u16::from_be_bytes([*high, 0]),
            _ => 0,
        };
        total += u32::from(half);
    }
    while total >> 16 != 0 {
        total = (total & 0xffff) + (total >> 16);
    }
    !(total as u16)
}

/// Send one renewal now, whatever the lease says, and do not wait.
///
/// The moment a renewal truly falls due is a day away, so the loop will not
/// send one inside a run. This makes an acknowledgement arrive **while the
/// loop is running**, which is the only way to see the loop read a datagram
/// and re-record the lease from it. It does not fake the schedule: `due` is
/// untouched and `renewals_sent` still reads zero, because the loop did not
/// decide this.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn force_one_renewal() -> bool {
    send_a_renewal().is_ok()
}

/// Hold a packet for an address that **will** be answered.
///
/// The stranger above is for the giving-up path and must stay unanswerable.
/// This is its opposite, and the only way to see the other half: a packet held
/// for an address the segment does answer, so that an answer arrives, the
/// loop reads it, and the packet goes out instead of being given up on.
///
/// The name server rather than the gateway, because the gateway's hardware
/// address is already known by the time the loop starts -- everything at boot
/// talked to it -- and a send to a known address does not hold.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn hold_one_that_can_be_answered() -> bool {
    let name_server = [10, 0, 2, 3];
    let offered = send_to_neighbour::send_to(name_server, 0x0800, b"for the idle loop to send on");
    matches!(offered, Err(send_to_neighbour::unsent::address_unknown))
}

/// Whether the idle probe has watched the loop for long enough.
///
/// Long enough means **several intervals**, not several passes: a probe that
/// stopped after a fixed number of wakes could pass with the interval set to
/// anything at all, including zero.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn idle_probe_is_over(passes: u32) -> bool {
    // Long enough for a packet held when the loop started to pass the span it
    // is given to wait, and then some.
    //
    // The interval is half that span, so a round at the third interval sits
    // exactly **on** the boundary -- and the boundary is `>`, not `>=`. Three
    // rounds measured a loop running on time and sweeping nothing, which is
    // not a demonstration. Five rounds clears it with an interval to spare.
    // Derived, not chosen. A packet held when the loop starts must pass the
    // span it is given to wait, and the boundary is `>`, not `>=`: a round
    // landing exactly *on* it sweeps nothing.
    //
    // **This has now caught me twice.** At an interval of half the span, round
    // three sat on the boundary; the interval then became a quarter and round
    // five sat on it again. So the number is computed from the two constants
    // that decide it, plus one round to clear the boundary and one for margin,
    // and a later change to either cannot put it back on the edge.
    const intervals_to_the_boundary: u32 =
        (waiting_packets::waits_for / periodic_attention::interval_ticks()) as u32;
    const enough_rounds: u32 = intervals_to_the_boundary + 2;
    const enough_passes: u32 = enough_rounds * periodic_attention::interval_ticks() as u32;
    passes >= enough_passes && periodic_attention::rounds_run() >= enough_rounds
}

/// Say what the idle loop's attention has amounted to, from inside the loop.
#[cfg(feature = "network_idle_probe")]
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn report_what_attention_has_done(
    serial: &mut crate::console::serial_port,
    passes: u32,
    held_for_the_loop: bool,
    held_answerable: bool,
    renewal_forced: bool,
    gate: &network_gate_report,
) {
    use core::fmt::Write;

    let done = what_attention_has_done();
    let waiting = published_waiting_packets::with_waiting_packets(|packets| packets.held_count())
        .unwrap_or_default();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.network_device.attention","level":"info","passes":{},"rounds":{},"declined":{},"unreadable":{},"given_up_on":{},"interval":{},"waiting_now":{},"held_for_the_loop":{},"asked_again":{},"asked_times":{},"ask_again_after":{},"asks_at_most":{},"renewals_sent":{},"renewals_refused":{},"lease_seconds":{},"renewal_moment_known":{},"frames_read":{},"frames_acted_on":{},"answers_heard":{},"sent_after_waiting":{},"held_answerable":{},"questions_outstanding":{},"gate_accepted":{},"gate_turned_away":{},"turned_away_elsewhere":{},"turned_away_protocol":{},"turned_away_port":{},"datagrams":{},"leases_reread":{},"renewal_forced":{},"gate_cases":{},"gate_as_expected":{},"case_echo_for_us":{},"case_datagram_on_our_port":{},"case_addressed_elsewhere":{},"case_protocol_unhandled":{},"case_port_unhandled":{},"case_not_a_packet":{},"case_refused_by_a_rule":{},"gate_accepted_moved":{},"gate_refused_moved":{},"policy_rules":{},"policy_default_refuses":{},"allowed_by_rule":{},"refused_by_rule":{},"refused_by_default":{}}}"#,
        passes,
        done.rounds,
        done.declined,
        done.unreadable,
        done.given_up_on,
        done.interval,
        waiting,
        held_for_the_loop,
        done.asked_again,
        done.asked_times,
        done.ask_again_after,
        done.asks_at_most,
        done.renewals_sent,
        done.renewals_refused,
        done.lease_seconds,
        done.renewal_moment_known,
        done.frames_read,
        done.frames_acted_on,
        done.answers_heard,
        done.sent_after_waiting,
        held_answerable,
        done.questions_outstanding,
        done.gate_accepted,
        done.gate_turned_away,
        done.turned_away_elsewhere,
        done.turned_away_protocol,
        done.turned_away_port,
        done.datagrams,
        done.leases_reread,
        renewal_forced,
        gate.cases,
        gate.as_expected,
        gate.echo_for_us,
        gate.datagram_on_our_port,
        gate.addressed_elsewhere,
        gate.protocol_unhandled,
        gate.port_unhandled,
        gate.not_a_packet,
        gate.refused_by_a_rule,
        gate.accepted_moved,
        gate.refused_moved,
        done.policy_rules,
        done.policy_default_refuses,
        done.allowed_by_rule,
        done.refused_by_rule,
        done.refused_by_default
    );
}

/// What came of giving up on packets that waited past answering.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_expiry_report {
    /// Whether a clock reading could be taken at all. Without one there is no
    /// expiry, and saying so is better than sweeping against a guess.
    pub reading_available: bool,
    /// Whether a packet was held for a stranger with the clock readable, so
    /// that there is something with a measurable age to give up on at all.
    pub held_with_a_time: bool,
    /// What was waiting, and how long the oldest had waited, before any of
    /// this. These are the packets the stranger run left behind.
    pub waiting_before: usize,
    /// How many of those were held when the clock could not be read, and so
    /// have an age nobody can measure. Expiry cannot reach these, by design:
    /// guessing an age is how a packet held moments ago gets dropped as
    /// ancient.
    pub unknown_time_before: usize,
    pub longest_wait_before: u64,
    /// A sweep taken **before** anything had waited long enough. This must
    /// free nothing: a sweep that empties the table whatever the clock says is
    /// not an expiry, it is a drop.
    pub swept_early: usize,
    /// How far the clock moved while waiting for the budget to elapse, and how
    /// many reads that took.
    pub waited_ticks: u64,
    pub reads: u32,
    /// The sweep taken once the budget had elapsed, and what was left.
    pub swept: usize,
    pub waiting_after: usize,
    pub longest_wait_after: u64,
    /// The budget itself, in ticks, so the record carries the number it was
    /// judged against rather than leaving a reader to look it up.
    pub waits_for: u64,
}

/// Give up on packets that have waited past answering.
///
/// The first use of [ADR 0343](../../../docs/adr/0343-a-moment-in-which-to-read-a-clock.md)'s
/// clock, and what it was built for. The stranger run leaves packets waiting
/// for an address, and until now **nothing ever took them back**.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn give_up_on_what_waited_too_long() -> network_expiry_report {
    use waiting_packets::waits_for;

    // Bounded: a clock that stopped must not hang the run. Sized from the
    // measured cost of one tick, with room to spare.
    const most_reads: u32 = 1 << 26;

    // No clock, no expiry. Refusing is the honest answer: without a reading
    // there is no way to tell what has waited too long, and the alternative is
    // to drop packets against a number nobody measured.
    let Some(began) = quiet_moment::tick_now() else {
        return network_expiry_report {
            reading_available: false,
            held_with_a_time: false,
            waiting_before: 0,
            unknown_time_before: 0,
            longest_wait_before: 0,
            swept_early: 0,
            waited_ticks: 0,
            reads: 0,
            swept: 0,
            waiting_after: 0,
            longest_wait_after: 0,
            waits_for,
        };
    };

    // Hold one packet for a stranger **now**, with a clock that can be read.
    //
    // The packets the delivery run left behind were held at `lib.rs:357`,
    // before the timer was armed at 681, so their age is unknown and expiry
    // cannot reach them -- which is the whole point of the `None` above, and is
    // why this cannot be measured on those alone. This goes through the same
    // `send_to` as everything else: the address is unknown, so the payload is
    // held, and this time the tick it was held at is real.
    let stranger = [10, 0, 2, 201];
    let offered = send_to_neighbour::send_to(stranger, 0x0800, b"a packet with a knowable age");
    let held_with_a_time = matches!(offered, Err(send_to_neighbour::unsent::address_unknown));

    // Read what is waiting, and take the early sweep, under one borrow. The
    // spin below takes none: holding the table while waiting a whole second
    // would shut out the handler that is the only thing able to empty it.
    let (waiting_before, unknown_time_before, longest_wait_before, swept_early) =
        published_waiting_packets::with_waiting_packets(|packets| {
            (
                packets.held_count(),
                packets.held_at_an_unknown_time(),
                packets.longest_wait(began).unwrap_or_default(),
                packets.expire(began, waits_for),
            )
        })
        .unwrap_or((0, 0, 0, 0));

    let mut reads = 0;
    let mut now = began;
    while now.saturating_sub(began) <= waits_for && reads < most_reads {
        reads += 1;
        now = quiet_moment::tick_now().unwrap_or(now);
        core::hint::spin_loop();
    }

    let (swept, waiting_after, longest_wait_after) =
        published_waiting_packets::with_waiting_packets(|packets| {
            let swept = packets.expire(now, waits_for);
            (
                swept,
                packets.held_count(),
                packets.longest_wait(now).unwrap_or_default(),
            )
        })
        .unwrap_or((0, 0, 0));

    network_expiry_report {
        reading_available: true,
        held_with_a_time,
        waiting_before,
        unknown_time_before,
        longest_wait_before,
        swept_early,
        waited_ticks: now.saturating_sub(began),
        reads,
        swept,
        waiting_after,
        longest_wait_after,
        waits_for,
    }
}

/// What came of actually arming the device's interrupt.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_armed_report {
    /// Whether the handler was given what it needs to service the device.
    pub published: bool,
    pub line: u8,
    /// Whether the line was unmasked, read back from the controllers rather
    /// than assumed from the write having been issued.
    pub unmasked: bool,
    /// How many times a handler serviced the device, and how many of those
    /// could not read its status byte. The second must be zero: a service that
    /// cannot read the byte cannot lower the pin.
    pub serviced: u32,
    pub unreadable: u32,
    /// What the last service read out of the byte. Bit zero is a queue the
    /// device advanced -- evidence the handler saw a real signal rather than
    /// merely ran.
    pub last_signal: u8,
    /// Whether the pin is still asserted now. If a handler ran and the pin is
    /// down, the handler is what lowered it.
    pub pin_asserted: bool,
    /// Whether the line survived the mask policy being applied afterwards.
    pub still_unmasked: bool,
}

/// Arm the device's interrupt, and see whether one arrives.
///
/// **Order matters and is the mitigation, not a check.** The handler is given
/// what it needs *before* the line is unmasked, because the pin is already
/// asserted and the interrupt arrives on the first instruction after the
/// unmask. There is no window afterwards, and an unhandled vector is a triple
/// fault rather than a wrong number.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn arm_the_device_interrupt() -> network_armed_report {
    let mut report = network_armed_report {
        published: false,
        line: device_interrupts::line_unassigned,
        unmasked: false,
        serviced: 0,
        unreadable: 0,
        last_signal: 0,
        pin_asserted: false,
        still_unmasked: false,
    };

    let how = ask_how_the_device_interrupts();
    if !how.found || !how.wired {
        return report;
    }
    report.line = how.line;

    // Where the status byte is. Read from the device rather than kept by this
    // function, so that the handler and the driver cannot disagree about it.
    let Ok(Some((base, length))) =
        published_network_device::with_network_device(|device| device.interrupt_status_region())
    else {
        return report;
    };

    // First: make servicing possible.
    report.published = network_interrupt::publish(base, length, how.line);
    if !report.published {
        return report;
    }

    // Only then: open the path.
    report.unmasked = interrupts::unmask_network_line(how.line);
    if !report.unmasked {
        return report;
    }

    // The pin was asserted before this ran, so an interrupt is already due.
    // Give it somewhere to land: a short window with interrupts enabled.
    for _ in 0..(1u32 << 12) {
        if network_interrupt::serviced_count() > 0 {
            break;
        }
        core::hint::spin_loop();
    }

    report.serviced = network_interrupt::serviced_count();
    report.unreadable = network_interrupt::unreadable_count();
    report.last_signal = network_interrupt::last_signal_seen();
    report.pin_asserted = ask_how_the_device_interrupts().pin_asserted;
    report.still_unmasked = interrupts::network_line_is_unmasked(how.line);
    report
}

/// How the device could be made to interrupt, if anything were listening.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_interrupt_report {
    pub found: bool,
    /// 1 to 4 for INTA# to INTD#, 0 for a function with no pin at all.
    pub pin: u8,
    /// The controller input firmware wired that pin to, or 255 for none.
    pub line: u8,
    pub pin_disabled: bool,
    pub pin_asserted: bool,
    pub message_signalled: bool,
    pub message_signalled_extended: bool,
    /// Whether legacy wired delivery is available, and whether **anything**
    /// is. These are the two answers the next brick depends on.
    pub wired: bool,
    pub possible: bool,
}

/// Ask the device how it could interrupt.
///
/// Reads configuration space and writes nothing. Delivery needs a mechanism --
/// a vector, an entry, a controller input unmasked -- and **which of those
/// applies is not a choice this kernel gets to make.** It is a property of the
/// function, and a different one for each of the three ways PCI delivers an
/// interrupt. Building the wrong one is work spent on a mechanism the device
/// does not have.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn ask_how_the_device_interrupts() -> network_interrupt_report {
    use device_pci::{locate, located};
    use virtio_pci::{network_device as network_function, vendor};

    let mut report = network_interrupt_report {
        found: false,
        pin: 0,
        line: device_interrupts::line_unassigned,
        pin_disabled: false,
        pin_asserted: false,
        message_signalled: false,
        message_signalled_extended: false,
        wired: false,
        possible: false,
    };

    // The selector latch is one shared resource for the whole bus. Reading it
    // is sound only under the conditions ADR 0288 sets out -- one processor,
    // interrupts masked, nobody else using the latch -- which hold here for
    // the same reason they hold for every other reader in this file: this runs
    // during bring-up, before interrupts are armed. Nothing is written.
    use device_region::configuration_access;
    let mut access = configuration_ports::ports;
    let address = match locate(vendor, network_function, |at| access.read(at)) {
        located::one(address) => address,
        _ => return report,
    };
    let seen = device_interrupts::read(address, |at| access.read(at));

    report.found = true;
    report.pin = seen.pin;
    report.line = seen.line;
    report.pin_disabled = seen.pin_disabled;
    report.pin_asserted = seen.pin_asserted;
    report.message_signalled = seen.message_signalled;
    report.message_signalled_extended = seen.message_signalled_extended;
    report.wired = seen.wired();
    report.possible = seen.possible();
    report
}

/// What the device has been signalling while nobody listened.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_signal_report {
    /// Whether the device describes an interrupt-status byte at all. The
    /// capability has been decoded since the beginning and never mapped, so
    /// this was unknown rather than absent.
    pub described: bool,
    /// What it held before anything was asked of the device. Read-to-clear,
    /// so this also arms the measurement: whatever it reports was signalled
    /// before now, and the next read reports only what came after.
    pub before: u8,
    pub before_read: bool,
    /// What it held after a frame was sent and an answer read. Bit 0 is a
    /// queue the device advanced.
    pub after: u8,
    pub after_read: bool,
    /// And immediately again, with nothing in between. Must be nothing: the
    /// register clears on read, and a second read that still reports a signal
    /// is a register that does not clear -- which would make every reading of
    /// it a lie about when the signal happened.
    pub again: u8,
    pub frames: u32,
    /// Whether the function's interrupt pin is still asserted once the status
    /// byte has been read down to zero.
    ///
    /// This is the acknowledgement question, and a handler cannot be written
    /// without its answer: **if reading the byte is what lowers the line**,
    /// then a handler must read it or the device will re-interrupt forever on
    /// a level-triggered input. If the line stayed up, something else would
    /// have to lower it.
    pub pin_asserted_afterwards: bool,
    pub pin_checked_afterwards: bool,
}

/// Ask the device whether it has been signalling.
///
/// No interrupt is taken here and none is configured. The question is narrower
/// and has to be settled first: **is the device telling anybody?** A driver
/// that polls cannot tell the difference between a device that signals and one
/// that does not, and the whole case for wiring an interrupt rests on there
/// being something to deliver.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn ask_what_the_device_signals() -> network_signal_report {
    use published_network_device::with_network_device;

    const most_polls: u32 = 1 << 19;

    let mut report = network_signal_report {
        described: false,
        before: 0,
        before_read: false,
        after: 0,
        after_read: false,
        again: 0,
        frames: 0,
        pin_asserted_afterwards: false,
        pin_checked_afterwards: false,
    };

    let Ok(mac) = with_network_device(|device| device.mac()) else {
        return report;
    };

    // Arm it: read once, so that anything reported afterwards was signalled
    // after this point and not at some time during bring-up.
    let _ = with_network_device(|device| {
        report.described = device.signals();
        if let Some(bits) = device.signalled() {
            report.before = bits;
            report.before_read = true;
        }
    });
    if !report.described {
        return report;
    }

    // Give the device something to signal about.
    let gateway = [10, 0, 2, 2];
    let mut body = [0u8; 28];
    body[0..2].copy_from_slice(&[0, 1]);
    body[2..4].copy_from_slice(&[0x08, 0x00]);
    body[4] = 6;
    body[5] = 4;
    body[6..8].copy_from_slice(&1u16.to_be_bytes());
    body[8..14].copy_from_slice(&mac);
    body[14..18].copy_from_slice(&own_address::address_or_unassigned());
    body[24..28].copy_from_slice(&gateway);
    let _ = send_to_neighbour::send_to(gateway, ethernet_arrival::address_resolution, &body);

    let mut frame = [0u8; 1522];
    let mut polls = 0;
    while report.frames == 0 && polls < most_polls {
        polls += 1;
        match with_network_device(|device| device.receive(&mut frame)) {
            Ok(Ok(Some(_))) => report.frames += 1,
            Ok(Ok(None)) => continue,
            _ => break,
        }
    }

    let _ = with_network_device(|device| {
        if let Some(bits) = device.signalled() {
            report.after = bits;
            report.after_read = true;
        }
        // And at once again, with nothing done in between.
        if let Some(bits) = device.signalled() {
            report.again = bits;
        }
    });

    // The status byte now reads zero. Ask the bus whether the pin followed it
    // down. Done outside the device borrow, because this reaches the bus and
    // not the device's own registers.
    let how = ask_how_the_device_interrupts();
    report.pin_checked_afterwards = how.found;
    report.pin_asserted_afterwards = how.pin_asserted;
    report
}

/// What came of letting whatever arrived go to whoever wanted it.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_delivery_report {
    pub registered: usize,
    /// Registering a second handler for a protocol that already has one.
    /// Refused, rather than silently ordered.
    pub duplicate_refusal: &'static str,
    /// How many frames were read, and what became of each.
    pub read: u32,
    pub delivered: u32,
    pub unclaimed: u32,
    pub not_for_us: u32,
    pub unreadable: u32,
    /// What the handlers themselves saw. A count the dispatcher keeps is a
    /// count of what it *decided*; these are kept by the handlers, and are
    /// the only evidence that a decision turned into a call.
    pub resolution_seen: u32,
    /// How many questions this host put on the wire, and how many it could
    /// not, with the name of the last reason it could not.
    ///
    /// Before this, `neighbours::ask` recorded a question and nothing sent
    /// one: a packet was held for an answer to a question that was never
    /// asked.
    pub questions_asked: u32,
    pub questions_unasked: u32,
    pub why_unasked: &'static str,
    /// How many of those were questions, and what came of answering them.
    pub resolution_questions: u32,
    /// Whether a question built here -- not one that arrived -- was accepted by
    /// the dispatcher. The segment never asks, so without this the answering
    /// path has nothing to answer.
    pub question_put_to_us: bool,
    /// How many arriving packets asked to be echoed, and what came of
    /// answering them.
    pub echo_questions: u32,
    pub echo_answers: u32,
    pub echo_answers_refused: u32,
    pub echo_answers_declined: u32,
    /// Whether a ping built here -- not one that arrived -- was accepted by the
    /// dispatcher. Nothing on this segment pings us either.
    pub ping_put_to_us: bool,
    /// How many packets were waiting for an address when it was learned, how
    /// many then went out, and how many still could not be sent.
    pub waited_for_an_address: u32,
    pub sent_after_waiting: u32,
    pub unsent_after_waiting: u32,
    /// Whether a packet to a host this kernel had never heard of was held back
    /// rather than dropped, and how many destinations were waiting at that
    /// moment.
    pub held_for_a_stranger: bool,
    pub waiting_now: u32,
    /// Whether an answer naming that stranger as the holder of its address was
    /// accepted by the dispatcher. Nothing on this segment answers for an
    /// address nobody holds, so without it the release path never runs.
    pub answer_put_to_us: bool,
    pub resolution_answers: u32,
    pub resolution_answers_refused: u32,
    pub resolution_answers_declined: u32,
    pub internet_seen: u32,
    /// Whether a handler could borrow the device while it ran. The whole
    /// reason dispatch happens outside the borrow: a handler called from
    /// inside one would be refused by its own dispatcher.
    pub handler_reached_device: bool,
}

/// What the ARP handler counted.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static resolution_arrivals: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// How many arriving resolution messages were questions, how many were
/// answered, how many answers the device refused, and how many questions this
/// kernel declined because the claim would not have been true.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static resolution_questions: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static resolution_answers: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static resolution_answers_refused: core::sync::atomic::AtomicU32 =
    core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static resolution_answers_declined: core::sync::atomic::AtomicU32 =
    core::sync::atomic::AtomicU32::new(0);
/// How many arriving packets asked this kernel to echo them, and what came of
/// answering.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static echo_questions: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static echo_answers: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static echo_answers_refused: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static echo_answers_declined: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// How many packets were waiting for an address when it was learned, how many
/// then went out, and how many still could not be sent.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static waited_for_an_address: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static sent_after_waiting: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static unsent_after_waiting: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static datagram_arrivals: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static leases_reread: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static internet_arrivals: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
static handler_borrowed_device: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

/// Read a reply from the address server and re-record the lease.
///
/// The acknowledgement to a renewal. Until the gate above existed a UDP
/// arrival was read, counted and dropped, so a renewal sent from the idle loop
/// was never heard answered -- only the boot probe, which waits for one, ever
/// saw an acknowledgement.
///
/// A reply that cannot be read, or that answers a different exchange, is
/// ignored: a lease is the one thing here with a deadline attached, and
/// re-recording it from a message this host cannot vouch for would set that
/// deadline from a stranger.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn read_an_address_reply(packet: &[u8], ours: [u8; 4]) {
    use core::sync::atomic::Ordering;

    let Ok(head) = internet_header::read(packet) else {
        return;
    };
    let Some(datagram) = packet.get(head.payload_at..head.payload_at + head.payload_bytes) else {
        return;
    };
    // `head.to`, not `ours`. The pseudo-header the sender summed over carries
    // the address it SENT to, and a reply from the address server is
    // broadcast: summing against this host's own address instead fails the
    // checksum on exactly the message the gate was just taught to accept.
    let Ok(read) = internet_udp::read(datagram, head.from, head.to, dynamic_address::client_port)
    else {
        return;
    };
    let Some(message) = datagram.get(read.payload_at..read.payload_at + read.payload_bytes) else {
        return;
    };
    let Ok(mac) = published_network_device::with_network_device(|device| device.mac()) else {
        return;
    };
    // The same identity the loop sends its renewals under, so an
    // acknowledgement to somebody else's exchange is refused by the reader
    // rather than believed here.
    let Ok(again) = dynamic_address::read_acknowledgement(message, mac, 0x4b45_4550, ours) else {
        return;
    };
    the_lease::granted(again.lease_seconds, quiet_moment::tick_now());
    leases_reread.fetch_add(1, Ordering::Relaxed);
}

/// Handle an arriving ARP message by learning from it.
///
/// What the bespoke loop in `speak_to_network_device` does by hand, as a
/// handler that is given the frame rather than going looking for one.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn resolution_arrived(seen: &ethernet_arrival::arrival, frame: &[u8]) {
    use core::sync::atomic::Ordering;

    resolution_arrivals.fetch_add(1, Ordering::Relaxed);
    // And prove, from inside a handler, that the device is reachable: a
    // handler called while the dispatcher held it would be refused here.
    if published_network_device::with_network_device(|device| device.mac()).is_ok() {
        handler_borrowed_device.store(true, Ordering::Relaxed);
    }
    if let Ok(said) = address_resolution::read(frame, seen) {
        let _ = published_neighbours::with_neighbours(|known| known.learn(&said));

        // An address just learned may be one a packet is waiting for. Taken
        // out from under the table's borrow and sent after it is released:
        // `send_to` takes the neighbour table and then the device, and holding
        // a third lock across that would be a second ordering to get right.
        let mut waiting = [0u8; waiting_packets::most_body_bytes];
        let taken = published_waiting_packets::with_waiting_packets(|packets| {
            packets.take_for(said.sender_protocol, &mut waiting)
        });
        if let Ok(Some((carrying, bytes))) = taken {
            waited_for_an_address.fetch_add(1, Ordering::Relaxed);
            if send_to_neighbour::send_to(said.sender_protocol, carrying, &waiting[..bytes]).is_ok()
            {
                sent_after_waiting.fetch_add(1, Ordering::Relaxed);
            } else {
                unsent_after_waiting.fetch_add(1, Ordering::Relaxed);
            }
        }

        // And answer, if it was a question about us. Asking is how this kernel
        // reaches others; answering is how others reach it, and until now only
        // one of the two was built.
        if said.operation == address_resolution::request {
            resolution_questions.fetch_add(1, Ordering::Relaxed);
        }
        let Ok(mac) = published_network_device::with_network_device(|device| device.mac()) else {
            return;
        };
        let mut reply = [0u8; 64];
        match answer_resolution::answer_for(
            &mut reply,
            &said,
            mac,
            own_address::address_or_unassigned(),
        ) {
            Ok(length) => {
                let sent = published_network_device::with_network_device(|device| {
                    device.send(&reply[..length])
                });
                if matches!(sent, Ok(Ok(_))) {
                    resolution_answers.fetch_add(1, Ordering::Relaxed);
                } else {
                    resolution_answers_refused.fetch_add(1, Ordering::Relaxed);
                }
            }
            // Not a question at all: the common case, and not a refusal to
            // answer one.
            Err(answer_resolution::unanswered::not_a_request) => {}
            Err(_) => {
                resolution_answers_declined.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn internet_arrived(seen: &ethernet_arrival::arrival, frame: &[u8]) {
    use core::sync::atomic::Ordering;

    internet_arrivals.fetch_add(1, Ordering::Relaxed);

    let Some(packet) = frame.get(seen.body_at..seen.body_at + seen.body_bytes) else {
        return;
    };

    // The gate, before any consumer. Until now each consumer decided for
    // itself and nothing counted what was turned away, so a packet this host
    // ignored and a packet it never received looked alike.
    let ours = own_address::address_or_unassigned();
    let allowed = match arrival_gate::judge(packet, ours) {
        Ok(allowed) => allowed,
        Err(why) => {
            // Which reason it was is counted inside the gate, by reason. A
            // string kept here as well would be a second place to keep right.
            let _ = why;
            return;
        }
    };

    if let arrival_gate::allowed::datagram { to_port, .. } = allowed {
        // A datagram on a port this host answers. Until now a UDP arrival was
        // read, counted and dropped, so the acknowledgement to a renewal sent
        // from the idle loop was never read -- the renewal was confirmed only
        // by the boot probe that waits for one.
        datagram_arrivals.fetch_add(1, Ordering::Relaxed);
        if to_port == dynamic_address::client_port {
            read_an_address_reply(packet, ours);
        }
        return;
    }

    let mut reply = [0u8; 320];
    match answer_echo::answer_for(
        &mut reply,
        packet,
        own_address::address_or_unassigned(),
        0x4e49,
    ) {
        Ok(said) => {
            echo_questions.fetch_add(1, Ordering::Relaxed);
            // Back along the same path it came: an address, not a wire.
            let sent = send_to_neighbour::send_to(
                said.to,
                ethernet_arrival::internet,
                &reply[..said.packet_bytes],
            );
            if sent.is_ok() {
                echo_answers.fetch_add(1, Ordering::Relaxed);
            } else {
                echo_answers_refused.fetch_add(1, Ordering::Relaxed);
            }
        }
        // Carrying something this does not answer. The common case, and not a
        // refusal to answer a ping.
        Err(answer_echo::unanswered::not_a_control_message)
        | Err(answer_echo::unanswered::not_an_echo_request) => {}
        Err(_) => {
            echo_questions.fetch_add(1, Ordering::Relaxed);
            echo_answers_declined.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Ask a question, then let whatever arrives go where it belongs.
///
/// The first receive in this kernel that does not know what it is waiting for.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn deliver_what_arrives() -> network_delivery_report {
    use core::sync::atomic::Ordering;
    use deliveries::{deliveries as delivery_table, delivery, registration_named};
    use ethernet_arrival::{address_resolution as carries_resolution, internet};
    use published_network_device::with_network_device;

    const most_polls: u32 = 1 << 19;
    const frames_wanted: u32 = 8;

    let mut table = delivery_table::new();
    let mut report = network_delivery_report {
        registered: 0,
        duplicate_refusal: "",
        read: 0,
        delivered: 0,
        unclaimed: 0,
        not_for_us: 0,
        unreadable: 0,
        resolution_seen: 0,
        questions_asked: 0,
        questions_unasked: 0,
        why_unasked: "none",
        resolution_questions: 0,
        question_put_to_us: false,
        echo_questions: 0,
        echo_answers: 0,
        echo_answers_refused: 0,
        echo_answers_declined: 0,
        ping_put_to_us: false,
        waited_for_an_address: 0,
        sent_after_waiting: 0,
        unsent_after_waiting: 0,
        held_for_a_stranger: false,
        waiting_now: 0,
        answer_put_to_us: false,
        resolution_answers: 0,
        resolution_answers_refused: 0,
        resolution_answers_declined: 0,
        internet_seen: 0,
        handler_reached_device: false,
    };

    if table
        .register(carries_resolution, resolution_arrived)
        .is_err()
        || table.register(internet, internet_arrived).is_err()
    {
        report.duplicate_refusal = "registration_failed";
        return report;
    }
    // A second handler for a protocol that already has one. Reported, because
    // a refusal nothing observes is a refusal nobody knows is there.
    report.duplicate_refusal = match table.register(carries_resolution, internet_arrived) {
        Ok(()) => "",
        Err(error) => registration_named(error),
    };
    report.registered = table.registered();

    let Ok(mac) = with_network_device(|device| device.mac()) else {
        return report;
    };

    // Ask something, so that there is something to arrive. What is sent is
    // deliberately not what is waited for: nothing below waits at all.
    let gateway = [10, 0, 2, 2];
    let mut body = [0u8; 28];
    body[0..2].copy_from_slice(&[0, 1]);
    body[2..4].copy_from_slice(&[0x08, 0x00]);
    body[4] = 6;
    body[5] = 4;
    body[6..8].copy_from_slice(&1u16.to_be_bytes());
    body[8..14].copy_from_slice(&mac);
    body[14..18].copy_from_slice(&own_address::address_or_unassigned());
    body[24..28].copy_from_slice(&gateway);
    for _ in 0..frames_wanted {
        let _ = send_to_neighbour::send_to(gateway, carries_resolution, &body);
    }

    // Read under the borrow; dispatch outside it. The frame is copied out of
    // the device's buffer by `receive`, so there is nothing left to hold.
    let mut frame = [0u8; 1522];
    let mut polls = 0;
    while report.read < frames_wanted && polls < most_polls {
        polls += 1;
        let read = match with_network_device(|device| device.receive(&mut frame)) {
            Ok(Ok(Some(read))) => read,
            Ok(Ok(None)) => continue,
            _ => break,
        };
        report.read += 1;
        match table.deliver(&frame[..read], mac) {
            delivery::delivered(_)
            | delivery::unclaimed(_)
            | delivery::not_for_us
            | delivery::unreadable => {}
        }
    }

    // Everything above came off the wire, and these tallies describe only
    // that. They are read **before** the question below is put in, because
    // `delivered + unclaimed + not_for_us + unreadable == read` is what proves
    // no frame was lost, and a frame this kernel handed to its own dispatcher
    // was never read from the device. Letting it into these numbers would
    // break the invariant to make room for a measurement -- the wrong way
    // round.
    report.delivered = table.delivered();
    report.unclaimed = table.unclaimed();
    report.not_for_us = table.not_for_us();
    report.unreadable = table.unreadable();
    report.resolution_seen = resolution_arrivals.load(Ordering::Relaxed);
    report.internet_seen = internet_arrivals.load(Ordering::Relaxed);

    // Nothing on this segment ever asks who holds our address -- measured:
    // every one of the messages above was a reply to a question of ours. So
    // the answering path has no question to answer, and would sit unexercised
    // on the one machine that could exercise it.
    //
    // This feeds it one. The frame below **did not arrive from the wire**: it
    // is built here, as another host would build it, and handed to the *same*
    // dispatcher the real frames went through. Calling the answering function
    // directly would prove only that it works, and nothing about whether it is
    // wired to anything.
    let asker = [0x52, 0x54, 0x00, 0xaa, 0xbb, 0xcc];
    let ours = own_address::address_or_unassigned();
    let mut question = [0u8; 42];
    question[0..6].copy_from_slice(&mac);
    question[6..12].copy_from_slice(&asker);
    question[12..14].copy_from_slice(&carries_resolution.to_be_bytes());
    question[14..16].copy_from_slice(&[0, 1]);
    question[16..18].copy_from_slice(&[0x08, 0x00]);
    question[18] = 6;
    question[19] = 4;
    question[20..22].copy_from_slice(&address_resolution::request.to_be_bytes());
    question[22..28].copy_from_slice(&asker);
    question[28..32].copy_from_slice(&[10, 0, 2, 99]);
    question[38..42].copy_from_slice(&ours);
    report.question_put_to_us = matches!(table.deliver(&question, mac), delivery::delivered(_));

    report.questions_asked = questions_asked.load(Ordering::Relaxed);
    report.questions_unasked = questions_unasked.load(Ordering::Relaxed);
    report.why_unasked = why_a_question_did_not_go_out();
    report.resolution_questions = resolution_questions.load(Ordering::Relaxed);
    report.resolution_answers = resolution_answers.load(Ordering::Relaxed);
    report.resolution_answers_refused = resolution_answers_refused.load(Ordering::Relaxed);
    report.resolution_answers_declined = resolution_answers_declined.load(Ordering::Relaxed);

    // And a ping, for the same reason and in the same way: nothing on this
    // segment pings us either, so the answering path would go unexercised.
    // Built here, handed to the same dispatcher, and plainly not from the wire.
    let mut ping = [0u8; 1522];
    ping[0..6].copy_from_slice(&mac);
    ping[6..12].copy_from_slice(&asker);
    ping[12..14].copy_from_slice(&ethernet_arrival::internet.to_be_bytes());
    let mut message = [0u8; 16];
    message[0] = 8;
    message[4..6].copy_from_slice(&0x4c49u16.to_be_bytes());
    message[6..8].copy_from_slice(&1u16.to_be_bytes());
    // Eight bytes, because the message is sixteen and its header is eight. An
    // unchecked copy of a literal one byte longer panicked the kernel here,
    // which is the whole reason the rest of this file copies with `get_mut`.
    message[8..16].copy_from_slice(b"anomalou");
    let sum = internet_checksum::checksum(&message);
    message[2..4].copy_from_slice(&sum.to_be_bytes());
    if let Ok(header) =
        // From the gateway, whose hardware address this kernel learned above.
        // A ping from a host it has never heard of is answered and then
        // **refused at the send**, because there is nowhere to send it: this
        // kernel does not queue a packet behind a question it has yet to ask.
        // Measured, with 10.0.2.99 as the sender: questions 1, answers 0,
        // refused 1.
        internet_header::write(&mut ping[14..], gateway, ours, 1, message.len(), 1)
    {
        ping[14 + header..14 + header + message.len()].copy_from_slice(&message);
        report.ping_put_to_us = matches!(
            table.deliver(&ping[..14 + header + message.len()], mac),
            delivery::delivered(_)
        );
    }
    report.echo_questions = echo_questions.load(Ordering::Relaxed);
    report.echo_answers = echo_answers.load(Ordering::Relaxed);
    report.echo_answers_refused = echo_answers_refused.load(Ordering::Relaxed);
    report.echo_answers_declined = echo_answers_declined.load(Ordering::Relaxed);

    // And the gap ADR 0341 named, closed: speak to a host this kernel has
    // never heard of, and see whether the packet is held instead of dropped.
    // The address is chosen to be one nothing will ever answer, so the packet
    // stays held and the hold itself is what is observed -- an answer would
    // take it out again and leave nothing to see.
    let stranger = [10, 0, 2, 123];
    let held_before = send_to_neighbour::send_to(stranger, ethernet_arrival::internet, b"waiting");
    report.held_for_a_stranger =
        matches!(held_before, Err(send_to_neighbour::unsent::address_unknown))
            && published_waiting_packets::with_waiting_packets(|packets| {
                packets.waiting_for(stranger)
            }) == Ok(true);
    report.waiting_now =
        published_waiting_packets::with_waiting_packets(|packets| packets.held_count() as u32)
            .unwrap_or_default();
    // Holding is half of it. The other half -- the packet going out when the
    // answer arrives -- needs the answer, and nothing on this segment answers
    // for an address nobody holds. So the answer is built and handed to the
    // same dispatcher, as the question and the ping above are, and it names
    // the stranger as the holder of its own address.
    //
    // Without this the release path would read as working and never have run:
    // measured, `waited_for_an_address` was 0 with the hold in place.
    let mut answer = [0u8; 42];
    answer[0..6].copy_from_slice(&mac);
    answer[6..12].copy_from_slice(&asker);
    answer[12..14].copy_from_slice(&carries_resolution.to_be_bytes());
    answer[14..16].copy_from_slice(&[0, 1]);
    answer[16..18].copy_from_slice(&[0x08, 0x00]);
    answer[18] = 6;
    answer[19] = 4;
    answer[20..22].copy_from_slice(&2u16.to_be_bytes());
    answer[22..28].copy_from_slice(&asker);
    answer[28..32].copy_from_slice(&stranger);
    answer[32..38].copy_from_slice(&mac);
    answer[38..42].copy_from_slice(&ours);
    report.answer_put_to_us = matches!(table.deliver(&answer, mac), delivery::delivered(_));

    report.waited_for_an_address = waited_for_an_address.load(Ordering::Relaxed);
    report.sent_after_waiting = sent_after_waiting.load(Ordering::Relaxed);
    report.unsent_after_waiting = unsent_after_waiting.load(Ordering::Relaxed);
    report.handler_reached_device = handler_borrowed_device.load(Ordering::Relaxed);
    report
}

/// What came of asking the segment for an address.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_address_report {
    /// What this kernel held before asking. Must be nothing: the point of the
    /// whole exchange is that the address is granted and not assumed.
    pub held_before: bool,
    pub discovered: bool,
    pub discover_refusal: &'static str,
    /// The address offered, and by whom.
    pub offered: [u8; 4],
    pub offer_refusal: &'static str,
    pub claimed: bool,
    pub claim_refusal: &'static str,
    /// The address acknowledged, which is what this kernel then holds.
    pub granted: [u8; 4],
    pub granted_by: [u8; 4],
    /// How long the address was granted for, and whether the server said at
    /// all. Zero with `lease_named` false means it did not say, which is not a
    /// lease of no length.
    pub lease_seconds: u32,
    pub lease_named: bool,
    pub held_after: bool,
    /// What the exchange cost, in reads of the receive queue.
    pub polls: u32,
}

/// Ask the segment for an address, and keep what it grants.
///
/// Four messages: a broadcast asking for anything, an offer, a request naming
/// the offer being accepted, and an acknowledgement. The third is the one that
/// matters for correctness -- an offer is not a grant, and a host that starts
/// using an offered address has taken one that was never given it.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn ask_for_an_address() -> network_address_report {
    use dynamic_address::{
        address_named, claim_bytes, claim_request, client_port, discover_request,
        read_acknowledgement, read_offer, reply_bytes, request_bytes, server_port,
    };
    use published_network_device::with_network_device;

    // Chosen so that a reply meant for this exchange can be told from one
    // meant for anybody else. Fixed rather than random: there is no source of
    // randomness here, and inventing one that is really a constant would be
    // worse than a constant that says so.
    const identity: u32 = 0x414e_4f4d;
    // Measured: both replies arrived on the FIRST read of the queue, so the
    // exchange costs two polls when the segment is answering. This is some
    // seven times the slowest ARP answer seen on this backend (around
    // seventeen thousand reads), which is the nearest thing to a comparable
    // wait, and two of these fit inside the fifteen seconds QEMU is given
    // where two of the previous 1 << 22 did not -- that budget was never
    // reached, it was waited out, and the run was killed.
    const most_polls: u32 = 1 << 17;

    let mut report = network_address_report {
        held_before: own_address::address().is_some(),
        discovered: false,
        discover_refusal: "",
        offered: [0; 4],
        offer_refusal: "",
        claimed: false,
        claim_refusal: "",
        granted: [0; 4],
        granted_by: [0; 4],
        lease_seconds: 0,
        lease_named: false,
        held_after: false,
        polls: 0,
    };

    let Ok(mac) = with_network_device(|device| device.mac()) else {
        report.discover_refusal = "no_device";
        return report;
    };

    // Ask. Broadcast, from no address at all, because there is none to send
    // from yet -- which is the whole reason for asking.
    let mut message = [0u8; request_bytes];
    if let Err(error) = discover_request(&mut message, mac, identity) {
        report.discover_refusal = address_named(error);
        return report;
    }
    match broadcast_datagram(&message, [0; 4], [0xff; 4], client_port, server_port) {
        Ok(()) => report.discovered = true,
        Err(refusal) => {
            report.discover_refusal = refusal;
            return report;
        }
    }

    // Listen for the offer.
    let mut reply = [0u8; reply_bytes];
    let offer = match awaits_datagram(mac, client_port, &mut reply, most_polls) {
        Some((length, polls)) => {
            report.polls += polls;
            match read_offer(&reply[..length], mac, identity) {
                Ok(offer) => offer,
                Err(error) => {
                    report.offer_refusal = address_named(error);
                    return report;
                }
            }
        }
        None => {
            report.offer_refusal = "nothing_offered";
            return report;
        }
    };
    report.offered = offer.address;

    // Accept it, naming the server whose offer this is. An offer is not a
    // grant: a host that starts using an offered address has taken one that
    // was never given it.
    let mut claim = [0u8; claim_bytes];
    if let Err(error) = claim_request(&mut claim, mac, identity, offer.address, offer.server) {
        report.claim_refusal = address_named(error);
        return report;
    }
    match broadcast_datagram(&claim, [0; 4], [0xff; 4], client_port, server_port) {
        Ok(()) => report.claimed = true,
        Err(refusal) => {
            report.claim_refusal = refusal;
            return report;
        }
    }

    // And the acknowledgement, which is the grant.
    match awaits_datagram(mac, client_port, &mut reply, most_polls) {
        Some((length, polls)) => {
            report.polls += polls;
            match read_acknowledgement(&reply[..length], mac, identity, offer.address) {
                Ok(acknowledged) => {
                    report.granted = offer.address;
                    report.granted_by = offer.server;
                    own_address::keep(offer.address, offer.server);
                    // Remember how long it was granted for. Until now this
                    // option went unread and the address was held as though it
                    // were this host's for ever.
                    //
                    // The clock reads nothing useful here -- this runs long
                    // before the timer is armed -- so the moment is not
                    // knowable, and `the_lease::due` says so rather than
                    // renewing at once. What the server said is still worth
                    // keeping: it is the only place it is ever said.
                    the_lease::granted(acknowledged.lease_seconds, quiet_moment::tick_now());
                    report.lease_seconds = acknowledged.lease_seconds.unwrap_or_default();
                    report.lease_named = acknowledged.lease_seconds.is_some();
                }
                Err(error) => {
                    report.claim_refusal = address_named(error);
                    return report;
                }
            }
        }
        None => {
            report.claim_refusal = "nothing_acknowledged";
            return report;
        }
    }

    report.held_after = own_address::address().is_some();
    report
}

/// Send one UDP datagram to every host on the segment.
///
/// Broadcast at both layers, because a host with no address can neither be
/// replied to nor addressed: the hardware destination is every host and so is
/// the protocol one. This is the one send in this kernel that does **not** go
/// through [`send_to_neighbour`], and cannot -- there is nothing to look up.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn broadcast_datagram(
    payload: &[u8],
    from: [u8; 4],
    to: [u8; 4],
    from_port: u16,
    to_port: u16,
) -> Result<(), &'static str> {
    datagram_to(payload, [0xff; 6], from, to, from_port, to_port)
}

/// Send one UDP datagram to one station, or to every one.
///
/// The hardware destination is a parameter because a renewing client sends to
/// the server it already knows, from the address it already holds, and a
/// client with no address sends to everybody. The two differ in that one
/// field and in nothing else, so they are one function.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn datagram_to(
    payload: &[u8],
    hardware: [u8; 6],
    from: [u8; 4],
    to: [u8; 4],
    from_port: u16,
    to_port: u16,
) -> Result<(), &'static str> {
    use published_network_device::with_network_device;
    use send_to_neighbour::{frame_to, most_frame_bytes};

    let mut datagram = [0u8; 640];
    let Ok(datagram_bytes) =
        internet_udp::write(&mut datagram, from, to, from_port, to_port, payload)
    else {
        return Err("datagram_refused");
    };

    let mut packet = [0u8; 680];
    // `write` returns the length of the HEADER, not of the packet -- the same
    // convention `ethernet` uses, and the opposite of what this code assumed
    // at first. Reading it as the whole made the subtraction below underflow,
    // and the kernel panicked on a slice index of 18446744073709551382.
    let Ok(header_bytes) =
        internet_header::write(&mut packet, from, to, 17, datagram_bytes, 0x4e49)
    else {
        return Err("packet_refused");
    };
    let packet_bytes = header_bytes + datagram_bytes;
    // Copied through a checked slice rather than an indexed one. `write` has
    // already refused a buffer too small for both, so this cannot fail; it is
    // written this way because the version that could not fail did, and a
    // panic in a send path is a frame length deciding whether this kernel
    // keeps running.
    let Some(room) = packet.get_mut(header_bytes..packet_bytes) else {
        return Err("packet_refused");
    };
    room.copy_from_slice(&datagram[..datagram_bytes]);

    with_network_device(|device| {
        let mut frame = [0u8; most_frame_bytes];
        let Ok(length) = frame_to(
            &mut frame,
            hardware,
            device.mac(),
            ethernet_arrival::internet,
            &packet[..packet_bytes],
        ) else {
            return Err("frame_refused");
        };
        match device.send(&frame[..length]) {
            Ok(()) => Ok(()),
            Err(_) => Err("device_refused"),
        }
    })
    .unwrap_or(Err("no_device"))
}

/// Read until a UDP datagram addressed to `port` arrives.
///
/// Returns how many bytes of payload it carried and how many reads it took.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn awaits_datagram(
    mac: [u8; 6],
    port: u16,
    into: &mut [u8],
    most_polls: u32,
) -> Option<(usize, u32)> {
    use ethernet_arrival::{addressed, read as read_arrival};
    use published_network_device::with_network_device;

    with_network_device(|device| {
        let mut frame = [0u8; 1522];
        for polls in 0..most_polls {
            let Ok(Some(read)) = device.receive(&mut frame) else {
                continue;
            };
            let Ok(seen) = read_arrival(&frame[..read], mac) else {
                continue;
            };
            // Addressed here or to everybody: the offer comes back as a
            // broadcast, because this host has no address to receive it at.
            if seen.to != addressed::to_us && seen.to != addressed::broadcast {
                continue;
            }
            if seen.carrying != ethernet_arrival::internet {
                continue;
            }
            let packet = &frame[seen.body_at..seen.body_at + seen.body_bytes];
            let Ok(header) = internet_header::read(packet) else {
                continue;
            };
            let datagram = &packet[header.payload_at..header.payload_at + header.payload_bytes];
            // The addresses come from the header and are handed in, because a
            // UDP sum covers them: a datagram checked against the wrong pair
            // is a datagram whose sum was never really checked.
            let Ok(datagram_read) = internet_udp::read(datagram, header.from, header.to, port)
            else {
                continue;
            };
            let at = datagram_read.payload_at;
            let bytes = datagram_read.payload_bytes;
            if bytes > into.len() || at + bytes > datagram.len() {
                continue;
            }
            into[..bytes].copy_from_slice(&datagram[at..at + bytes]);
            return Some((bytes, polls + 1));
        }
        None
    })
    .ok()
    .flatten()
}

/// What came of sending to a host by its protocol address.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub struct network_addressed_report {
    /// Sending to a host whose address was never learned. Must refuse, and
    /// must refuse **without touching the device**.
    pub unknown_refusal: &'static str,
    /// Sending to the host that answered earlier, by its protocol address
    /// alone. Nothing in this call names a hardware address.
    pub sent: bool,
    pub sent_bytes: usize,
    pub sent_refusal: &'static str,
    /// Whether the segment answered the frame that was addressed by lookup.
    pub answered: bool,
    /// What the table has outstanding once the refused send has returned.
    ///
    /// The refusal says to ask again later; this is what says there will be
    /// anything to ask about. Without it, "records the question on the way
    /// out" is a claim nothing observes -- removing the line that does it
    /// changed no live result until this field existed.
    pub asked_after_refusal: [u8; 4],
    /// And whether it answered one addressed to a host that does not exist,
    /// which is the control: if this is true as well, the destination field
    /// is not what got the first frame delivered.
    pub answered_fiction: bool,
}

/// Send to a host by its protocol address, and see whether that is enough.
///
/// The question this answers is not "does a frame go out" -- that was settled
/// four bricks ago -- but whether a caller can now send to 10.0.2.2 **without
/// naming six bytes of hardware address anywhere**.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn send_to_network_neighbour() -> network_addressed_report {
    use published_network_device::with_network_device;
    use send_to_neighbour::{send_to, unsent_named};

    // An ARP request for this kernel's own address, as the body. Any host
    // answering it proves the frame reached it; what is being tested is how
    // the frame was addressed, not what it asked.
    let mut body = [0u8; 28];
    body[0..2].copy_from_slice(&[0, 1]);
    body[2..4].copy_from_slice(&[0x08, 0x00]);
    body[4] = 6;
    body[5] = 4;
    body[6..8].copy_from_slice(&1u16.to_be_bytes());
    // Likewise: the address this kernel was granted, not one it assumed. If
    // the grant were dropped this would go out as all zeroes, which is what
    // makes keeping it load-bearing rather than decorative.
    body[14..18].copy_from_slice(&own_address::address_or_unassigned());
    body[24..28].copy_from_slice(&[10, 0, 2, 2]);

    let mut report = network_addressed_report {
        unknown_refusal: "",
        sent: false,
        sent_bytes: 0,
        sent_refusal: "",
        asked_after_refusal: [0; 4],
        answered: false,
        answered_fiction: false,
    };

    // A host nothing has ever asked about. This must refuse by lookup, before
    // any device is borrowed.
    if let Some(mac) = with_network_device(|device| device.mac()).ok()
        && mac != [0; 6]
    {
        report.unknown_refusal = match send_to([10, 0, 2, 77], 0x0806, &body) {
            Ok(_) => "",
            Err(error) => unsent_named(error),
        };
        // What the refused send left behind for a later attempt to use.
        if let Ok(Some(outstanding)) =
            published_neighbours::with_neighbours(|known| known.asked_about())
        {
            report.asked_after_refusal = outstanding;
        }
    }

    // Fill the device's own address into the body now that it is known.
    let Ok(mac) = with_network_device(|device| device.mac()) else {
        return report;
    };
    body[8..14].copy_from_slice(&mac);

    match send_to([10, 0, 2, 2], 0x0806, &body) {
        Ok(bytes) => {
            report.sent = true;
            report.sent_bytes = bytes;
        }
        Err(error) => {
            report.sent_refusal = unsent_named(error);
            return report;
        }
    }
    report.answered = awaits_answer(mac);

    // The control. The same frame to a hardware address no host holds: if the
    // segment answers this too, then the destination field is not what
    // delivered the first one and the lookup proved nothing.
    let fiction = [0x02, 0x00, 0x00, 0x0d, 0xea, 0xd1];
    let _ = with_network_device(|device| {
        let mut frame = [0u8; send_to_neighbour::most_frame_bytes];
        if let Ok(length) =
            send_to_neighbour::frame_to(&mut frame, fiction, device.mac(), 0x0806, &body)
        {
            let _ = device.send(&frame[..length]);
        }
    });
    report.answered_fiction = awaits_answer(mac);
    report
}

/// Read until an ARP reply addressed to this interface arrives, or the segment
/// stays quiet.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
fn awaits_answer(mac: [u8; 6]) -> bool {
    use address_resolution::{read as read_resolution, reply};
    use ethernet_arrival::{
        address_resolution as carries_resolution, addressed, read as read_arrival,
    };
    use published_network_device::with_network_device;

    // Long enough that a quiet result means quiet. Measured on this backend:
    // an answer arrives either on the first read or after some fourteen to
    // seventeen thousand.
    const most_polls: u32 = 1 << 21;

    with_network_device(|device| {
        let mut frame = [0u8; 1522];
        for _ in 0..most_polls {
            match device.receive(&mut frame) {
                Ok(Some(read)) => {
                    let Ok(seen) = read_arrival(&frame[..read], mac) else {
                        continue;
                    };
                    if seen.to != addressed::to_us || seen.carrying != carries_resolution {
                        continue;
                    }
                    if read_resolution(&frame[..read], &seen)
                        .is_ok_and(|said| said.operation == reply)
                    {
                        return true;
                    }
                }
                Ok(None) => continue,
                Err(_) => return false,
            }
        }
        false
    })
    .unwrap_or(false)
}

/// Ask the table what it knows, with no device and no frame involved.
///
/// The whole of this brick in one call. It borrows neither the device nor a
/// buffer, sends nothing and reads nothing from the segment: if an address
/// comes back out of here, the kernel kept it, because there is nowhere else
/// it could have come from.
#[cfg(all(not(test), not(feature = "virtio_network_probe")))]
pub fn recall_network_neighbour(protocol: [u8; 4]) -> network_recall_report {
    use address_resolution::{reply, resolution};
    use neighbours::learning_named;
    use published_neighbours::{busy_named, with_neighbours};

    match with_neighbours(|known| {
        let recalled = known.look_up(protocol);
        // And, with nothing outstanding, offer the table the very answer it
        // already believes. It must still refuse: believing a host because it
        // is already believed is how a cache is talked into keeping a lie
        // after the host it learned from has gone.
        let volunteered = resolution {
            operation: reply,
            sender_hardware: recalled.unwrap_or([1; 6]),
            sender_protocol: protocol,
            target_hardware: [0; 6],
            target_protocol: [0; 4],
        };
        let refusal = match known.learn(&volunteered) {
            Ok(_) => "",
            Err(error) => learning_named(error),
        };
        (known.known(), recalled, refusal)
    }) {
        Ok((count, recalled, unsolicited_refusal)) => network_recall_report {
            borrowed: true,
            refusal: "",
            known: count,
            recalled: recalled.unwrap_or([0; 6]),
            found: recalled.is_some(),
            unsolicited_refusal,
        },
        Err(error) => network_recall_report {
            borrowed: false,
            refusal: busy_named(error),
            known: 0,
            recalled: [0; 6],
            found: false,
            unsolicited_refusal: "",
        },
    }
}

#[cfg(test)]
mod workspace_mailbox;

#[cfg(test)]
mod workspace_queue;

#[cfg(all(
    feature = "interrupt_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
pub use interrupts::external_interrupt_health;
pub use interrupts::{external_interrupt_error, external_interrupt_state};

global_asm!(
    include_str!("x86_64/exception_entry.S"),
    owned_tls_enabled = const cfg!(all(any(feature = "owned_tls_test", feature = "linux_tls_test"), not(test))) as usize,
    options(att_syntax)
);
global_asm!(
    include_str!("x86_64/interrupt_entry.S"),
    owned_tls_enabled = const cfg!(all(any(feature = "owned_tls_test", feature = "linux_tls_test"), not(test))) as usize,
    options(att_syntax)
);
#[cfg(all(
    feature = "interrupt_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
global_asm!(
    include_str!("x86_64/interrupt_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "fault_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
global_asm!(
    include_str!("x86_64/fault_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "circle_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
global_asm!(
    include_str!("x86_64/circle_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "control_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
global_asm!(
    include_str!("x86_64/control_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "display_vessel_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
global_asm!(
    include_str!("x86_64/display_vessel_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "rite_test",
    not(feature = "ny_vessel_test"),
    not(feature = "shell_vessel_test"),
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
global_asm!(
    include_str!("x86_64/rite_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(feature = "ny_vessel_test", not(test)))]
global_asm!(
    include_str!("x86_64/ny_vessel_entry.S"),
    eager_console_cpu = const cfg!(feature = "ny_console_fp_loader_test") as usize,
    options(att_syntax)
);
#[cfg(all(
    any(
        feature = "scheduler_test",
        feature = "supervision_test",
        feature = "shell_vessel_test",
        feature = "input_wait_test",
        feature = "supervised_renderer_test",
        feature = "semantic_surface_transport_test"
    ),
    not(test)
))]
global_asm!(
    include_str!("x86_64/scheduler_test_entry.S"),
    owned_tls_enabled = const cfg!(all(any(feature = "owned_tls_test", feature = "linux_tls_test"), not(test))) as usize,
    options(att_syntax)
);
#[cfg(all(
    feature = "supervision_test",
    not(feature = "shell_vessel_test"),
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
global_asm!(
    include_str!("x86_64/supervision_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "shell_vessel_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
global_asm!(
    include_str!("x86_64/shell_vessel_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "input_wait_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
global_asm!(
    include_str!("x86_64/input_wait_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "supervised_renderer_test",
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
global_asm!(
    include_str!("x86_64/supervised_renderer_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(feature = "semantic_surface_presentation_test", not(test)))]
global_asm!(
    include_str!("x86_64/semantic_surface_presentation_test_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "semantic_surface_transport_test",
    not(feature = "semantic_surface_presentation_test"),
    not(test)
))]
global_asm!(
    include_str!("x86_64/semantic_surface_transport_test_entry.S"),
    options(att_syntax)
);

#[cfg(feature = "smoke_test")]
const qemu_exit_port: u16 = 0xf4;
#[cfg(feature = "smoke_test")]
const qemu_exit_success_value: u32 = 0x10;
#[cfg(feature = "smoke_test")]
const qemu_exit_failure_value: u32 = 0x11;

pub fn halt_forever() -> ! {
    // SAFETY: Every caller has reached a terminal kernel path. Clearing IF
    // prevents initialized device IRQs from re-entering failed kernel state;
    // NMI remains independently masked by Threshold during this milestone.
    unsafe {
        asm!(
            "cli",
            "2:",
            "hlt",
            "jmp 2b",
            options(nomem, nostack, noreturn)
        )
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

pub fn initialize_external_interrupts() -> Result<external_interrupt_state, external_interrupt_error>
{
    interrupts::initialize_external_interrupts()
}

pub fn enable_external_interrupts() -> bool {
    interrupts::enable_external_interrupts()
}

pub fn disable_external_interrupts() {
    interrupts::disable_external_interrupts()
}

pub fn with_external_interrupts_disabled<T>(operation: impl FnOnce() -> T) -> Option<T> {
    interrupts::with_external_interrupts_disabled(operation)
}

pub fn rearm_keyboard_input_after_loss() -> Option<u32> {
    interrupts::rearm_keyboard_input_after_loss()
}

#[cfg(all(feature = "native_enigma_store_test", not(test)))]
pub fn run_native_enigma_store_proof(serial: &mut crate::console::serial_port) {
    native_enigma_store_proof::run(serial);
}

#[must_use]
pub fn external_interrupts_enabled() -> bool {
    interrupts::interrupts_enabled()
}

pub fn wait_for_interrupt_if_idle(work_ready_if_disabled: impl FnOnce() -> bool) -> bool {
    interrupts::wait_for_interrupt_if_idle(work_ready_if_disabled)
}

#[must_use]
#[cfg(all(
    feature = "interrupt_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
pub fn read_external_interrupt_health() -> external_interrupt_health {
    interrupts::read_external_interrupt_health()
}

#[cfg(all(
    feature = "interrupt_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
pub fn run_interrupt_return_probe() -> bool {
    interrupts::run_interrupt_return_probe()
}

#[cfg(all(
    feature = "interrupt_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
pub fn interrupt_test_force_loss() -> bool {
    interrupts::interrupt_test_force_loss()
}

#[cfg(all(
    feature = "fault_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
pub fn run_fault_test() {
    exceptions::run_invalid_opcode_test(descriptors::kernel_code_selector)
}

#[cfg(all(
    feature = "circle_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test")
))]
pub fn run_circle_test() {
    circle_test::run()
}

#[cfg(all(
    feature = "control_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub fn run_control_test() {
    control_test::run()
}

#[cfg(all(
    feature = "memory_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub fn run_memory_test() {
    memory_test::run()
}

#[cfg(all(
    feature = "display_vessel_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub fn run_display_vessel_test(framebuffer: crate::boot_omen::framebuffer_info) -> ! {
    display_vessel_test::run(framebuffer)
}

#[cfg(all(
    feature = "rite_test",
    not(feature = "ny_vessel_test"),
    not(feature = "shell_vessel_test"),
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub fn run_rite_test(screen: crate::console::screen_console) {
    rite_test::run(screen)
}

#[cfg(all(feature = "ny_vessel_test", not(test)))]
pub fn run_ny_vessel_test(screen: crate::console::screen_console) {
    ny_vessel_test::run(screen)
}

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
pub fn run_scheduler_test() {
    scheduler_test::run()
}

#[cfg(all(
    feature = "supervision_test",
    not(feature = "shell_vessel_test"),
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub fn run_supervision_test() {
    supervision_test::run()
}

#[cfg(all(
    feature = "shell_vessel_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub fn run_shell_vessel_test(screen: crate::console::screen_console) {
    shell_vessel_test::run(screen)
}

#[cfg(all(
    feature = "input_wait_test",
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub fn run_input_wait_test() -> ! {
    input_wait_test::run()
}

#[cfg(all(
    feature = "supervised_renderer_test",
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
pub fn run_supervised_renderer_test(framebuffer: crate::boot_omen::framebuffer_info) -> ! {
    supervised_renderer_test::run(framebuffer)
}

#[cfg(all(
    feature = "semantic_surface_transport_test",
    not(feature = "semantic_surface_presentation_test"),
    not(test)
))]
pub fn run_semantic_surface_transport_test() -> ! {
    semantic_surface_transport_test::run()
}

#[cfg(all(feature = "semantic_surface_presentation_test", not(test)))]
pub fn run_semantic_surface_presentation_test(
    framebuffer: crate::boot_omen::framebuffer_info,
) -> ! {
    semantic_surface_presentation_test::run(framebuffer)
}

#[cfg(all(feature = "desktop_dev", not(test)))]
pub fn run_bootstrap_presentation(framebuffer: crate::boot_omen::framebuffer_info) {
    semantic_surface_presentation_test::run_bootstrap_presentation(framebuffer);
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
pub fn run_workspace(framebuffer: crate::boot_omen::framebuffer_info, _timing: [u64; 2]) -> ! {
    workspace_runtime::run(
        framebuffer,
        #[cfg(not(feature = "owned_workspace_test"))]
        _timing,
    )
}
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
global_asm!(
    include_str!("x86_64/workspace_runtime_entry.S"),
    options(att_syntax)
);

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
pub fn run_dispatcher_test() {
    dispatcher_runtime::run()
}

#[cfg(all(
    feature = "dispatcher_test",
    not(feature = "owned_dispatcher_test"),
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
global_asm!(
    include_str!("x86_64/dispatcher_runtime_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "owned_dispatcher_test",
    not(feature = "application_profile_test"),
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
#[cfg(not(feature = "owned_multi_region_test"))]
global_asm!(
    include_str!("x86_64/owned_dispatcher_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "owned_dispatcher_test",
    not(feature = "application_profile_test"),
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
#[cfg(feature = "owned_multi_region_test")]
global_asm!(
    include_str!("x86_64/owned_multi_region_entry.S"),
    owned_tls_enabled = const cfg!(all(any(feature = "owned_tls_test", feature = "linux_tls_test"), not(test))) as usize,
    owned_source_enabled = const cfg!(feature = "owned_source_test") as usize,
    owned_tls_proof_enabled = const cfg!(all(feature = "owned_tls_test", not(feature = "owned_source_test"))) as usize,
    options(att_syntax)
);
#[cfg(all(
    feature = "application_profile_test",
    not(feature = "ny_object_test"),
    not(feature = "native_application_test"),
    not(feature = "mixed_workspace_test"),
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
global_asm!(
    include_str!("x86_64/application_profile_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "ny_object_test",
    not(feature = "native_application_test"),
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
global_asm!(
    include_str!("x86_64/ny_object_entry.S"),
    options(att_syntax)
);
#[cfg(all(
    feature = "native_application_test",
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
global_asm!(
    include_str!("x86_64/native_application_entry.S"),
    owned_tls_enabled = const cfg!(all(any(feature = "owned_tls_test", feature = "linux_tls_test"), not(test))) as usize,
    options(att_syntax)
);

#[cfg(all(
    feature = "mixed_workspace_test",
    not(feature = "ny_object_test"),
    not(feature = "native_application_test"),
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
#[cfg(not(feature = "native_editor_workspace_test"))]
global_asm!(
    include_str!("x86_64/mixed_workspace_entry.S"),
    options(att_syntax)
);

#[cfg(all(
    feature = "mixed_workspace_test",
    not(feature = "ny_object_test"),
    not(feature = "native_application_test"),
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
#[cfg(feature = "native_editor_workspace_test")]
global_asm!(
    include_str!("x86_64/native_editor_workspace_entry.S"),
    options(att_syntax)
);

#[cfg(all(
    feature = "memory_test",
    not(feature = "input_wait_test"),
    not(feature = "supervised_renderer_test"),
    not(feature = "semantic_surface_transport_test"),
    not(test)
))]
mod zero_backing_test;
