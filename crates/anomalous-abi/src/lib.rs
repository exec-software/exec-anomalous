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
}
