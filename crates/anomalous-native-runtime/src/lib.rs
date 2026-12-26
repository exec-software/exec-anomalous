#![no_std]
#![forbid(unsafe_code)]
#![allow(non_camel_case_types, non_upper_case_globals)]

//! Experimental native startup data and a private, precommitted byte arena.
//! Descriptor values describe a launch; they cannot grant authority or map RAM.
//! The allocator only splits exclusively borrowed storage. It has no reset,
//! deallocation, growth, global allocator, or operating-system dependency.

#[path = "arena.rs"]
mod allocation;
mod console;
#[cfg(feature = "native_renderer_persistence")]
pub mod conversation_update;
mod edition;
pub mod execution_report;
pub mod manifest_report;
mod program_startup;
pub mod renderer_bridge;
mod startup;

pub use allocation::{arena, arena_error};
pub use console::{
    console_error, console_transport, console_writer, maximum_write_bytes, validate_console_text,
    validate_renderer_text,
};
pub use edition::{
    edition_error, edition_reader, edition_receipt, edition_transport, maximum_read_bytes,
};
pub use program_startup::{
    appearance_bridge_launch, appearance_bridge_startup_size, appearance_state_grant,
    conversation_bridge_launch, conversation_bridge_startup_size, conversation_state_grant,
    conversation_update_grant, conversation_update_launch, conversation_update_startup_size,
    desktop_bridge_launch, desktop_bridge_startup_size, desktop_state_grant, granted_handle,
    maximum_arena_bytes, maximum_edition_bytes, minimum_arena_bytes, program_descriptor,
    program_startup_error, program_startup_size, service, setup_bridge_launch,
    setup_bridge_startup_size, setup_completion_launch, setup_completion_startup_size,
    setup_state_grant, setup_state_launch, setup_state_startup_size, sidebar_bridge_launch,
    sidebar_bridge_startup_size, sidebar_state_grant,
};
pub use startup::{arena_byte_count, startup_descriptor, startup_error, startup_size};

/// Read monotonic milliseconds through the opt-in ANPG program gate.
pub const program_monotonic_clock_operation: u64 = 3;
/// Read the one setup-state snapshot through the opt-in ANPG v2 program gate.
pub const program_setup_state_read_operation: u64 = 6;
/// A single state transfer fits the existing all-or-nothing user-copy limit.
pub const setup_state_read_bytes: usize = 4096;

/// Operations restricted to the opt-in ANPG v3 setup scope.
pub const program_setup_sector_read_operation: u64 = 12;
pub const program_setup_sector_write_operation: u64 = 13;
pub const program_setup_sector_flush_operation: u64 = 14;
pub const program_setup_clock_read_operation: u64 = 15;
/// Stage one complete reply in an opt-in ANPG v4 through v9 bridge scope.
pub const program_renderer_reply_write_operation: u64 = 16;
/// Read the single immutable appearance snapshot in the ANPG v5 scope.
pub const program_appearance_state_read_operation: u64 = 17;
pub const appearance_state_read_bytes: usize = 4096;
/// Read the single immutable desktop snapshot in the ANPG v6 scope.
pub const program_desktop_state_read_operation: u64 = 18;
pub const desktop_state_read_bytes: usize = 4096;
/// Read the single immutable sidebar snapshot in the ANPG v7 scope.
pub const program_sidebar_state_read_operation: u64 = 19;
pub const sidebar_state_read_bytes: usize = 4096;
/// Read the single immutable conversation snapshot in the ANPG v8 or v9 scope.
pub const program_conversation_state_read_operation: u64 = 20;
pub const conversation_state_read_bytes: usize = 4096;
/// Read the one immutable proposal in the ANPG v9 scope, using the snapshot page.
pub const program_conversation_update_operation: u64 = 21;

/// Experimental ANPG register-gate results. These preserve the native packet
/// gate's numeric conventions; they are not the separate `rite_status` wire
/// vocabulary and do not stabilize a general application ABI.
pub mod program_status {
    pub const ok: u64 = 0;
    pub const denied: u64 = 2;
    pub const bad_address: u64 = 3;
    pub const invalid: u64 = 4;
    pub const closed: u64 = 5;
    pub const unavailable: u64 = 6;
    /// A valid scoped state read found no retained entry and committed no bytes.
    pub const absent: u64 = 7;
}
