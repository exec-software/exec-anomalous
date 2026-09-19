mod framebuffer;
mod serial;

pub use framebuffer::draw_boot_surface;
pub use framebuffer::draw_interrupt_failure;
pub use framebuffer::draw_interrupt_failure_surface;
pub use framebuffer::draw_memory_failure;
pub use framebuffer::draw_memory_failure_surface;
pub use framebuffer::draw_registered_interrupt_failure;
pub use framebuffer::draw_text_fallback;
pub use framebuffer::register_interrupt_failure_surface;
pub use framebuffer::screen_console;
#[cfg(all(feature = "supervised_renderer_test", not(test)))]
pub use framebuffer::withdraw_interrupt_failure_surface;
pub use serial::serial_port;
