#![no_std]
#![forbid(unsafe_code)]
#![allow(non_camel_case_types, non_upper_case_globals)]

//! Experimental, allocation-free wire types shared by Anomalous components.
//!
//! This crate deliberately contains data layout only. Transport, authorization,
//! and policy live above it. The ABI is not stable while Anomalous is pre-alpha.

use core::mem::size_of;

/// Magic bytes at the start of each semantic invocation envelope.
pub const invocation_magic: [u8; 4] = *b"ANOM";

/// Current experimental control-plane schema major version.
pub const abi_major: u16 = 0;

/// Current experimental control-plane schema minor version.
pub const abi_minor: u16 = 1;

/// A transport-independent 128-bit identifier.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[repr(C)]
pub struct id_128 {
    pub bytes: [u8; 16],
}

impl id_128 {
    pub const nil: Self = Self { bytes: [0; 16] };

    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self { bytes }
    }
}

/// The semantic intent carried by an [`invocation_header`].
///
/// A transparent integer wrapper keeps unknown wire values representable and
/// avoids the invalid-discriminant hazard of decoding bytes directly into a
/// Rust enum.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(transparent)]
pub struct invocation_kind(u16);

impl invocation_kind {
    /// Discover the objects and operations visible to a principal.
    pub const discover: Self = Self(1);
    /// Read state without mutating it.
    pub const inspect: Self = Self(2);
    /// Preview a mutation and its expected consequences.
    pub const preview: Self = Self(3);
    /// Apply an authorized mutation.
    pub const apply: Self = Self(4);
    /// Request cancellation of an in-flight action.
    pub const cancel: Self = Self(5);
    /// Request a compensating action for a completed mutation.
    pub const compensate: Self = Self(6);

    #[must_use]
    pub const fn from_raw(value: u16) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn is_known(self) -> bool {
        matches!(self.0, 1..=6)
    }
}

/// Flags for semantic invocation behavior.
pub mod invocation_flags {
    /// The caller requires a dry run and no externally visible mutation.
    pub const dry_run: u32 = 1 << 0;
    /// The caller permits an interactive authorization prompt.
    pub const allow_prompt: u32 = 1 << 1;
    /// The action carries a caller-selected idempotency key.
    pub const idempotent: u32 = 1 << 2;
    /// The caller requests a compensating action when one exists.
    pub const request_compensation: u32 = 1 << 3;
}

/// Rights requested by a first-wave kernel rite.
///
/// These bits describe kernel-granted surfaces rather than ambient process
/// authority. A shell vessel and a display-manager vessel should receive
/// different subsets even when both use the same transport.
pub mod rite_rights {
    /// Write bounded UTF-8 text or structured events to the visible console.
    pub const console_write: u64 = 1 << 0;
    /// Consume bounded physical-input events from the kernel input source.
    pub const input_read: u64 = 1 << 1;
    /// Terminate the calling task with an explicit status.
    pub const task_exit: u64 = 1 << 2;
    /// Yield the current task without transferring ownership or authority.
    pub const task_yield: u64 = 1 << 3;
    /// Submit bounded display updates to a framebuffer/display vessel surface.
    pub const display_update: u64 = 1 << 4;

    /// The initial text-shell vessel grant: prompt/output, keyboard input, and
    /// explicit exit. Display update is deliberately separate.
    pub const shell_minimum: u64 = console_write | input_read | task_exit;

    /// The initial display-manager vessel grant: display updates plus input.
    /// Console text remains a separate diagnostic/debugging authority.
    pub const display_manager_minimum: u64 = display_update | input_read | task_exit;

    pub const known: u64 = console_write | input_read | task_exit | task_yield | display_update;
}

/// First-wave kernel operations available to supervised shell/display vessels.
///
/// A transparent integer wrapper keeps unknown operation numbers ordinary data.
/// The kernel must reject unknown operations without interpreting payload bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(transparent)]
pub struct rite_operation(u16);

impl rite_operation {
    /// Write bounded text or structured output to a granted console surface.
    pub const console_write: Self = Self(1);
    /// Read one bounded input delivery, returning would-block when unavailable.
    pub const input_read: Self = Self(2);
    /// Exit the current task with a small status code.
    pub const task_exit: Self = Self(3);
    /// Cooperatively yield the current task.
    pub const task_yield: Self = Self(4);
    /// Submit a bounded display update to the display substrate.
    pub const display_update: Self = Self(5);

    #[must_use]
    pub const fn from_raw(value: u16) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn required_right(self) -> Option<u64> {
        match self.0 {
            1 => Some(rite_rights::console_write),
            2 => Some(rite_rights::input_read),
            3 => Some(rite_rights::task_exit),
            4 => Some(rite_rights::task_yield),
            5 => Some(rite_rights::display_update),
            _ => None,
        }
    }

    #[must_use]
    pub const fn is_known(self) -> bool {
        self.required_right().is_some()
    }
}

/// Kernel rite payload classification. The actual payload bytes remain bounded
/// by [`rite_call::payload_size`] and are interpreted only after operation,
/// rights, and schema checks succeed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(transparent)]
pub struct rite_payload_kind(u16);

impl rite_payload_kind {
    pub const none: Self = Self(0);
    pub const utf8_text: Self = Self(1);
    pub const structured_event: Self = Self(2);
    pub const input_request: Self = Self(3);
    pub const exit_status: Self = Self(4);
    pub const display_patch: Self = Self(5);

    #[must_use]
    pub const fn from_raw(value: u16) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn is_known(self) -> bool {
        matches!(self.0, 0..=5)
    }
}

/// Fixed payload for an explicit task-exit rite.
///
/// The reserved field gives this pre-alpha payload an exact, extensible shape.
/// It must remain zero until a later ABI revision assigns it meaning.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct rite_exit_payload {
    pub code: i32,
    pub reserved: u32,
}

impl rite_exit_payload {
    #[must_use]
    pub const fn new(code: i32) -> Self {
        Self { code, reserved: 0 }
    }

    #[must_use]
    pub const fn has_supported_body(&self) -> bool {
        self.reserved == 0
    }
}

/// Status returned by a kernel rite boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(transparent)]
pub struct rite_status(u16);

impl rite_status {
    pub const ok: Self = Self(0);
    pub const would_block: Self = Self(1);
    pub const denied: Self = Self(2);
    pub const bad_operation: Self = Self(3);
    pub const bad_payload: Self = Self(4);
    pub const limit_exceeded: Self = Self(5);
    pub const interrupted: Self = Self(6);
    pub const faulted: Self = Self(7);

    #[must_use]
    pub const fn from_raw(value: u16) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn is_known(self) -> bool {
        matches!(self.0, 0..=7)
    }
}

/// Fixed call prefix for the first supervised-vessel kernel boundary.
///
/// The prefix is deliberately smaller than the semantic-control invocation
/// envelope. It identifies one low-level kernel rite after a vessel has already
/// been launched with explicit sigils/rights. Variable payload bytes, when any,
/// immediately follow this header.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct rite_call {
    pub header_size: u16,
    pub operation: rite_operation,
    pub payload_kind: rite_payload_kind,
    pub reserved: u16,
    /// Caller-declared rights used to narrow a request. The kernel must compare
    /// these bits with a trusted vessel grant; this field confers no authority.
    pub rights_present: u64,
    pub payload_size: u32,
    /// Caller-declared request bound. A kernel-owned per-operation cap remains
    /// authoritative even when this value is larger.
    pub payload_limit: u32,
    pub trace_id: id_128,
}

impl rite_call {
    #[must_use]
    pub const fn new(
        operation: rite_operation,
        payload_kind: rite_payload_kind,
        rights_present: u64,
        payload_size: u32,
        payload_limit: u32,
        trace_id: id_128,
    ) -> Self {
        Self {
            header_size: size_of::<Self>() as u16,
            operation,
            payload_kind,
            reserved: 0,
            rights_present,
            payload_size,
            payload_limit,
            trace_id,
        }
    }

    /// Validate the fixed caller declaration only.
    ///
    /// Success does not authorize execution. The kernel must still match the
    /// caller's exact incarnation and compare rights_present with trusted state.
    #[must_use]
    pub const fn validate_prefix(&self) -> rite_status {
        if self.header_size as usize != size_of::<Self>() || self.reserved != 0 {
            return rite_status::bad_payload;
        }
        if !self.operation.is_known() {
            return rite_status::bad_operation;
        }
        if !self.payload_kind.is_known() || self.rights_present & !rite_rights::known != 0 {
            return rite_status::bad_payload;
        }
        let Some(required) = self.operation.required_right() else {
            return rite_status::bad_operation;
        };
        if self.rights_present & required == 0 {
            return rite_status::denied;
        }
        if self.payload_size > self.payload_limit {
            return rite_status::limit_exceeded;
        }
        rite_status::ok
    }
}

/// Fixed reply prefix for a kernel rite call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct rite_reply {
    pub header_size: u16,
    pub status: rite_status,
    pub payload_kind: rite_payload_kind,
    pub reserved: u16,
    pub payload_size: u32,
    /// Explicit wire-layout reservation. This closes the native x86-64
    /// alignment gap before the sequence field; it must remain zero on both
    /// sides of the boundary.
    pub reserved_2: u32,
    pub sequence: u64,
    pub trace_id: id_128,
}

impl rite_reply {
    #[must_use]
    pub const fn new(
        status: rite_status,
        payload_kind: rite_payload_kind,
        payload_size: u32,
        sequence: u64,
        trace_id: id_128,
    ) -> Self {
        Self {
            header_size: size_of::<Self>() as u16,
            status,
            payload_kind,
            reserved: 0,
            payload_size,
            reserved_2: 0,
            sequence,
            trace_id,
        }
    }

    #[must_use]
    pub const fn has_supported_header(&self) -> bool {
        self.header_size as usize == size_of::<Self>()
            && self.status.is_known()
            && self.payload_kind.is_known()
            && self.reserved == 0
            && self.reserved_2 == 0
    }
}

const _: () = {
    assert!(size_of::<rite_exit_payload>() == 8);
    assert!(core::mem::offset_of!(rite_exit_payload, code) == 0);
    assert!(core::mem::offset_of!(rite_exit_payload, reserved) == 4);

    assert!(size_of::<rite_call>() == 40);
    assert!(core::mem::offset_of!(rite_call, rights_present) == 8);
    assert!(core::mem::offset_of!(rite_call, payload_size) == 16);
    assert!(core::mem::offset_of!(rite_call, payload_limit) == 20);
    assert!(core::mem::offset_of!(rite_call, trace_id) == 24);

    assert!(size_of::<rite_reply>() == 40);
    assert!(core::mem::offset_of!(rite_reply, payload_size) == 8);
    assert!(core::mem::offset_of!(rite_reply, reserved_2) == 12);
    assert!(core::mem::offset_of!(rite_reply, sequence) == 16);
    assert!(core::mem::offset_of!(rite_reply, trace_id) == 24);
};

/// Fixed prefix for a typed invocation sent by a human or machine client.
///
/// Variable-length schema and payload bytes immediately follow this header.
/// Multi-byte fields use the target's native representation in milestone 0;
/// a canonical serialized encoding will be selected before this ABI stabilizes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct invocation_header {
    pub magic: [u8; 4],
    pub abi_major: u16,
    pub abi_minor: u16,
    pub header_size: u16,
    pub kind: invocation_kind,
    pub flags: u32,
    pub body_size: u32,
    pub reserved: u32,
    pub trace_id: id_128,
    pub invocation_id: id_128,
    pub principal_id: id_128,
    pub required_sigil: id_128,
}

impl invocation_header {
    /// Construct a header with explicit caller, trace, and capability identity.
    #[must_use]
    pub const fn new(
        kind: invocation_kind,
        flags: u32,
        body_size: u32,
        trace_id: id_128,
        invocation_id: id_128,
        principal_id: id_128,
        required_sigil: id_128,
    ) -> Self {
        Self {
            magic: invocation_magic,
            abi_major,
            abi_minor,
            header_size: size_of::<Self>() as u16,
            kind,
            flags,
            body_size,
            reserved: 0,
            trace_id,
            invocation_id,
            principal_id,
            required_sigil,
        }
    }

    /// Whether the envelope uses the current experimental schema and layout.
    #[must_use]
    pub fn has_supported_header(&self) -> bool {
        self.magic == invocation_magic
            && self.abi_major == abi_major
            && self.header_size as usize >= size_of::<Self>()
            && self.kind.is_known()
            && self.reserved == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invocation_header_layout_is_deliberate() {
        assert_eq!(size_of::<id_128>(), 16);
        assert_eq!(size_of::<invocation_header>(), 88);
    }

    #[test]
    fn new_invocation_identifies_the_current_schema() {
        let invocation = invocation_header::new(
            invocation_kind::preview,
            invocation_flags::dry_run,
            42,
            id_128::from_bytes([1; 16]),
            id_128::from_bytes([2; 16]),
            id_128::from_bytes([3; 16]),
            id_128::from_bytes([4; 16]),
        );

        assert!(invocation.has_supported_header());
        assert_eq!(invocation.body_size, 42);
        assert_eq!(invocation.flags, invocation_flags::dry_run);
    }

    #[test]
    fn unknown_invocation_kind_is_data_not_undefined_behavior() {
        let mut invocation = invocation_header::new(
            invocation_kind::discover,
            0,
            0,
            id_128::nil,
            id_128::nil,
            id_128::nil,
            id_128::nil,
        );
        invocation.kind = invocation_kind::from_raw(u16::MAX);

        assert_eq!(invocation.kind.raw(), u16::MAX);
        assert!(!invocation.has_supported_header());
    }

    #[test]
    fn rite_layouts_are_deliberate_and_allocation_free() {
        assert_eq!(size_of::<rite_operation>(), 2);
        assert_eq!(size_of::<rite_payload_kind>(), 2);
        assert_eq!(size_of::<rite_status>(), 2);
        assert_eq!(size_of::<rite_exit_payload>(), 8);
        assert_eq!(size_of::<rite_call>(), 40);
        assert_eq!(size_of::<rite_reply>(), 40);
    }

    #[test]
    fn rite_call_accepts_only_known_declared_bounded_prefixes() {
        let call = rite_call::new(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            12,
            128,
            id_128::from_bytes([7; 16]),
        );
        assert_eq!(call.validate_prefix(), rite_status::ok);

        let mut mutation = call;
        mutation.operation = rite_operation::from_raw(u16::MAX);
        assert_eq!(mutation.validate_prefix(), rite_status::bad_operation);

        mutation = call;
        mutation.rights_present = 0;
        assert_eq!(mutation.validate_prefix(), rite_status::denied);

        mutation = call;
        mutation.payload_size = 129;
        assert_eq!(mutation.validate_prefix(), rite_status::limit_exceeded);

        mutation = call;
        mutation.payload_kind = rite_payload_kind::from_raw(u16::MAX);
        assert_eq!(mutation.validate_prefix(), rite_status::bad_payload);

        mutation = call;
        mutation.rights_present = rite_rights::known | (1 << 63);
        assert_eq!(mutation.validate_prefix(), rite_status::bad_payload);
    }

    #[test]
    fn shell_and_display_manager_grants_are_separate() {
        assert_ne!(
            rite_rights::shell_minimum,
            rite_rights::display_manager_minimum
        );
        assert_eq!(rite_rights::shell_minimum & rite_rights::display_update, 0);
        assert_eq!(
            rite_rights::display_manager_minimum & rite_rights::console_write,
            0
        );
    }

    #[test]
    fn rite_exit_payload_has_an_exact_reserved_shape() {
        let payload = rite_exit_payload::new(-7);
        assert_eq!(payload.code, -7);
        assert!(payload.has_supported_body());

        let mut mutation = payload;
        mutation.reserved = 1;
        assert!(!mutation.has_supported_body());
    }

    #[test]
    fn rite_reply_rejects_unknown_status_and_reserved_bits() {
        let reply = rite_reply::new(
            rite_status::would_block,
            rite_payload_kind::none,
            0,
            9,
            id_128::from_bytes([8; 16]),
        );
        assert!(reply.has_supported_header());

        let mut mutation = reply;
        mutation.status = rite_status::from_raw(u16::MAX);
        assert!(!mutation.has_supported_header());

        mutation = reply;
        mutation.reserved = 1;
        assert!(!mutation.has_supported_header());

        mutation = reply;
        mutation.reserved_2 = 1;
        assert!(!mutation.has_supported_header());
    }
}
