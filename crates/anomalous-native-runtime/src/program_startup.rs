use crate::startup::user_end;

/// Launch data for a task that *carries a program it did not compile*.
///
/// The existing [`crate::startup_descriptor`] describes a first-party native
/// application: a fixed arena, a role, a scenario and a short document. That is
/// the right shape for a program whose behaviour is settled when it is built.
///
/// An interpreter is not that. The same image runs any edition, so what it will
/// do is decided by the edition it is handed, and the launch has to say which
/// edition, where its output goes, and — the part that matters for ADR 0093 —
/// **the most authority this task may ever grant to what it runs**.
///
/// A separate descriptor rather than a wider `startup_descriptor`: that one is
/// 128 bytes with invariants already in the field, and every validator of it
/// would have to change for the benefit of one new consumer. Nothing here
/// weakens it.
///
/// As with every descriptor in this crate, these values *describe* a launch.
/// They do not grant authority or map memory; the kernel's live binding for
/// each opaque handle remains authoritative.
pub const program_startup_size: usize = 256;

/// Arena bounds for a program-bearing task.
///
/// The fixed 32 KiB of a native application cannot hold an interpreter's
/// working memory — edition storage, values, text and a call stack — so this is
/// a range rather than a constant. It is still a range: a task that may ask for
/// any amount is a task whose footprint nobody has reasoned about.
pub const minimum_arena_bytes: u64 = 64 * 1024;
pub const maximum_arena_bytes: u64 = 64 * 1024 * 1024;

/// The largest edition this contract admits.
///
/// Sized from real editions rather than a round number: the largest built so
/// far is a scanner at roughly 469 KiB, and an order of magnitude above that
/// leaves room to grow without admitting an arbitrarily large one.
pub const maximum_edition_bytes: u64 = 16 * 1024 * 1024;

const argument_capacity: usize = 191;

/// Service families a program-bearing task may be granted.
///
/// This is the **ceiling**, not a request. ADR 0093 has the edition carry its
/// own declared surface, derived from its artifact; what actually runs is the
/// intersection of that and this. An interpreter admitted with only
/// `console_write` cannot be talked into reading a file by the edition it
/// loads, however that edition is written.
pub mod service {
    pub const console_write: u64 = 1 << 0;
    pub const file_read: u64 = 1 << 1;
    pub const clock_read: u64 = 1 << 2;

    /// Every family this contract knows. A bit outside it is refused rather
    /// than ignored, so a descriptor written against a newer vocabulary fails
    /// loudly on an older runtime instead of silently losing a grant.
    pub const known: u64 = console_write | file_read | clock_read;
}

/// A handle a launch actually granted, which cannot be written down any other
/// way.
///
/// Returning a bare `u64` would make the launch-time check advisory: code
/// inside the task could name any number it liked and the type system would
/// not object. On every mainstream system a console handle is an integer in a
/// table, and guessing, inheriting or reusing one is a well-worn way in.
///
/// So the number leaves this module only inside a value that nothing outside
/// can construct. Holding one *is* the proof that the launch granted it. The
/// kernel's live binding remains authoritative -- this cannot make a forged
/// handle work -- but it makes a forged handle something you cannot casually
/// express, and the grant travels with the handle rather than beside it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct granted_handle {
    value: u64,
    family: u64,
}

impl granted_handle {
    /// The raw value, for the one place that must speak to the kernel.
    ///
    /// Deliberately the only way out, and deliberately not `From`/`Into`: a
    /// conversion that reads as incidental is one that spreads.
    pub const fn raw(&self) -> u64 {
        self.value
    }

    /// Which family this handle was granted for, so a caller cannot pass a
    /// console handle to a file service and have it look well-typed.
    pub const fn family(&self) -> u64 {
        self.family
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum program_startup_error {
    arena,
    edition,
    console,
    services,
    arguments,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct program_descriptor {
    arena_base: u64,
    arena_length: u64,
    edition_handle: u64,
    edition_length: u64,
    console_handle: u64,
    granted_services: u64,
    arguments: [u8; argument_capacity],
    arguments_length: usize,
}

impl program_descriptor {
    /// Arguments are NUL-separated printable ASCII, as a command line is.
    ///
    /// Printable-only for the same reason the native application's document is:
    /// a launch value reaches logs, traces and a person's screen, and a control
    /// byte in any of those is a problem nobody asked for. An empty argument
    /// list is ordinary — most programs take none.
    pub fn try_new(
        arena_base: u64,
        arena_length: u64,
        edition_handle: u64,
        edition_length: u64,
        console_handle: u64,
        granted_services: u64,
        arguments: &[u8],
    ) -> Result<Self, program_startup_error> {
        if arena_base == 0
            || !arena_base.is_multiple_of(4096)
            || arena_length < minimum_arena_bytes
            || arena_length > maximum_arena_bytes
            || !arena_length.is_multiple_of(4096)
            || arena_base
                .checked_add(arena_length)
                .is_none_or(|end| end > user_end)
        {
            return Err(program_startup_error::arena);
        }
        if edition_handle == 0 || edition_length == 0 || edition_length > maximum_edition_bytes {
            return Err(program_startup_error::edition);
        }
        if granted_services & !service::known != 0 {
            return Err(program_startup_error::services);
        }
        // A handle and the grant that justifies it travel together. A console
        // handle without the grant is authority nobody authorised; the grant
        // without a handle is a promise that cannot be kept, and a task that
        // discovered the second at its first write would already be running.
        let writes_console = granted_services & service::console_write != 0;
        if writes_console == (console_handle == 0) {
            return Err(program_startup_error::console);
        }
        if console_handle != 0 && console_handle == edition_handle {
            return Err(program_startup_error::console);
        }
        if arguments.len() > argument_capacity
            || arguments
                .iter()
                .any(|byte| *byte != 0 && !(b' '..=b'~').contains(byte))
        {
            return Err(program_startup_error::arguments);
        }
        let mut stored = [0u8; argument_capacity];
        stored[..arguments.len()].copy_from_slice(arguments);
        Ok(Self {
            arena_base,
            arena_length,
            edition_handle,
            edition_length,
            console_handle,
            granted_services,
            arguments: stored,
            arguments_length: arguments.len(),
        })
    }

    pub const fn arena_base(&self) -> u64 {
        self.arena_base
    }
    pub const fn arena_length(&self) -> u64 {
        self.arena_length
    }
    pub const fn edition_handle(&self) -> u64 {
        self.edition_handle
    }
    pub const fn edition_length(&self) -> u64 {
        self.edition_length
    }
    /// The console, when this launch granted one.
    ///
    /// `None` is not an error: a program that only computes is a legitimate
    /// launch, and asking it to carry a console it may not use would be the
    /// ambient authority this contract exists to avoid.
    pub const fn console(&self) -> Option<granted_handle> {
        if self.granted_services & service::console_write != 0 && self.console_handle != 0 {
            Some(granted_handle { value: self.console_handle, family: service::console_write })
        } else {
            None
        }
    }
    pub const fn granted_services(&self) -> u64 {
        self.granted_services
    }
    pub fn arguments(&self) -> &[u8] {
        &self.arguments[..self.arguments_length]
    }

    /// Whether this launch admits a family at all.
    ///
    /// The question an interpreter asks before honouring an edition's request,
    /// and the whole of ADR 0093's intersection on this side of the boundary.
    pub const fn grants(&self, family: u64) -> bool {
        family != 0 && family & !service::known == 0 && self.granted_services & family == family
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const base: u64 = 0x1000_0000;

    fn valid() -> program_descriptor {
        program_descriptor::try_new(
            base,
            minimum_arena_bytes,
            7,
            334,
            9,
            service::console_write,
            b"scanner-cli\0--quiet",
        )
        .expect("a launch inside every bound is accepted")
    }

    #[test]
    fn a_launch_inside_every_bound_is_accepted() {
        let descriptor = valid();
        assert_eq!(descriptor.arena_length(), minimum_arena_bytes);
        assert_eq!(descriptor.edition_length(), 334);
        assert_eq!(descriptor.arguments(), b"scanner-cli\0--quiet");
    }

    #[test]
    fn the_arena_is_a_bounded_range_not_a_fixed_size() {
        // Unlike a native application's fixed 32 KiB, an interpreter sizes its
        // own working memory -- within limits that have been reasoned about.
        for length in [minimum_arena_bytes, 1 << 20, maximum_arena_bytes] {
            assert!(
                program_descriptor::try_new(base, length, 7, 334, 9, service::console_write, b"")
                    .is_ok(),
                "{length} is inside the range"
            );
        }
        for length in [0, 4096, minimum_arena_bytes - 4096, maximum_arena_bytes + 4096] {
            assert_eq!(
                program_descriptor::try_new(base, length, 7, 334, 9, service::console_write, b""),
                Err(program_startup_error::arena),
                "{length} is outside it"
            );
        }
        // Still page-aligned at both ends.
        assert_eq!(
            program_descriptor::try_new(base + 1, minimum_arena_bytes, 7, 334, 9, service::console_write, b""),
            Err(program_startup_error::arena)
        );
        assert_eq!(
            program_descriptor::try_new(base, minimum_arena_bytes + 1, 7, 334, 9, service::console_write, b""),
            Err(program_startup_error::arena)
        );
    }

    #[test]
    fn an_edition_must_exist_and_be_bounded() {
        for (handle, length) in [(0, 334), (7, 0), (7, maximum_edition_bytes + 1)] {
            assert_eq!(
                program_descriptor::try_new(base, minimum_arena_bytes, handle, length, 9, service::console_write, b""),
                Err(program_startup_error::edition)
            );
        }
    }

    #[test]
    fn a_handle_and_the_grant_that_justifies_it_travel_together() {
        // A console handle with no grant is authority nobody authorised.
        assert_eq!(
            program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 9, 0, b""),
            Err(program_startup_error::console)
        );
        // A grant with no handle is a promise that cannot be kept, and the task
        // would only discover it at its first write, already running.
        assert_eq!(
            program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 0, service::console_write, b""),
            Err(program_startup_error::console)
        );
        // Granting nothing at all is a legitimate launch: a program that only
        // computes needs no services.
        assert!(
            program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 0, 0, b"").is_ok()
        );
    }

    #[test]
    fn the_edition_and_the_console_are_not_the_same_handle() {
        assert_eq!(
            program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 7, service::console_write, b""),
            Err(program_startup_error::console)
        );
    }

    #[test]
    fn an_unknown_service_bit_is_refused_rather_than_ignored() {
        // A descriptor written against a newer vocabulary must fail loudly on
        // an older runtime, not quietly lose the grant it was counting on.
        assert_eq!(
            program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 9, service::known | 1 << 63, b""),
            Err(program_startup_error::services)
        );
    }

    #[test]
    fn a_granted_handle_is_the_only_way_to_name_one() {
        let descriptor = valid();
        let console = descriptor.console().expect("console_write was granted");
        assert_eq!(console.raw(), 9);
        assert_eq!(console.family(), service::console_write);

        // Granting nothing yields nothing to call with, rather than a number
        // the task could use anyway.
        let bare = program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 0, 0, b"")
            .expect("a program that only computes is a legitimate launch");
        assert!(bare.console().is_none());
    }

    #[test]
    fn the_ceiling_is_what_an_edition_is_measured_against() {
        let descriptor = program_descriptor::try_new(
            base, minimum_arena_bytes, 7, 334, 9,
            service::console_write | service::clock_read, b"",
        )
        .expect("two families granted");
        assert!(descriptor.grants(service::console_write));
        assert!(descriptor.grants(service::clock_read));
        // The one not granted stays refused however the edition asks.
        assert!(!descriptor.grants(service::file_read));
        // And asking for more than was granted is refused as a whole, rather
        // than silently succeeding for the part that was.
        assert!(!descriptor.grants(service::console_write | service::file_read));
        assert!(!descriptor.grants(0));
        assert!(!descriptor.grants(1 << 63));
    }

    #[test]
    fn arguments_are_bounded_printable_text() {
        assert_eq!(
            program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 9, service::console_write, &[b'a'; argument_capacity + 1]),
            Err(program_startup_error::arguments)
        );
        // A NUL separates arguments; anything else outside printable ASCII is
        // refused, because a launch value reaches logs and screens.
        assert_eq!(
            program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 9, service::console_write, b"ok\x07bell"),
            Err(program_startup_error::arguments)
        );
        assert!(program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 9, service::console_write, b"").is_ok());
    }

    #[test]
    fn the_descriptor_fits_the_size_this_contract_publishes() {
        assert!(core::mem::size_of::<program_descriptor>() <= program_startup_size);
    }
}
