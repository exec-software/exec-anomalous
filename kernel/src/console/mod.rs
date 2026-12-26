mod framebuffer;
mod serial;

pub use framebuffer::draw_boot_surface;
pub use framebuffer::draw_interrupt_failure;
pub use framebuffer::draw_interrupt_failure_surface;
pub use framebuffer::draw_memory_failure;
pub use framebuffer::draw_memory_failure_surface;
pub use framebuffer::draw_registered_interrupt_failure;
pub use framebuffer::draw_text_fallback;
#[cfg(feature = "native_renderer_baseline_test")]
pub(crate) use framebuffer::glyph;
pub use framebuffer::register_interrupt_failure_surface;
#[cfg(all(feature = "desktop_dev", not(test)))]
pub use framebuffer::restore_bootstrap_interrupt_failure_surface;
#[cfg(all(feature = "workspace_dev", not(test)))]
pub use framebuffer::restore_retired_interrupt_failure_surface;
pub use framebuffer::screen_console;
#[cfg(all(
    any(
        all(
            feature = "supervised_renderer_test",
            not(feature = "semantic_surface_transport_test")
        ),
        feature = "semantic_surface_presentation_test",
        all(
            any(
                all(feature = "workspace_dev", not(feature = "dispatcher_test")),
                all(
                    feature = "native_editor_workspace_test",
                    not(feature = "ny_object_test")
                ),
                feature = "native_application_test"
            ),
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
    ),
    not(test)
))]
pub use framebuffer::withdraw_interrupt_failure_surface;
pub use serial::serial_port;
