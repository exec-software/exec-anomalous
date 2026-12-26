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
/// ANPG v2 uses the same fixed span with an independent setup-state handle.
pub const setup_state_startup_size: usize = program_startup_size;
/// ANPG v3 carries independent scoped effects in the existing fixed span.
pub const setup_completion_startup_size: usize = program_startup_size;
/// ANPG v4 uses the same fixed span for a read-only setup bridge.
pub const setup_bridge_startup_size: usize = program_startup_size;
/// ANPG v5 grants an independent appearance snapshot and reply scope.
pub const appearance_bridge_startup_size: usize = program_startup_size;
/// ANPG v6 grants an independent desktop snapshot and reply scope.
pub const desktop_bridge_startup_size: usize = program_startup_size;
/// ANPG v7 grants an independent sidebar snapshot and reply scope.
pub const sidebar_bridge_startup_size: usize = program_startup_size;
/// ANPG v8 grants an independent conversation snapshot and reply scope.
pub const conversation_bridge_startup_size: usize = program_startup_size;
/// ANPG v9 binds a snapshot, a proposal and a staged reply to one task.
pub const conversation_update_startup_size: usize = program_startup_size;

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
    /// Read the one immutable setup-state entry bound by an ANPG v2 launch.
    pub const setup_state_read: u64 = 1 << 3;
    pub const setup_state_write: u64 = 1 << 4;
    pub const setup_clock_read: u64 = 1 << 5;
    pub const renderer_reply_write: u64 = 1 << 6;

    pub const setup_completion: u64 = setup_state_read | setup_state_write | setup_clock_read;
    pub const appearance_state_read: u64 = 1 << 7;
    pub const appearance_bridge: u64 = appearance_state_read | renderer_reply_write;
    pub const desktop_state_read: u64 = 1 << 8;
    pub const desktop_bridge: u64 = desktop_state_read | renderer_reply_write;
    pub const sidebar_state_read: u64 = 1 << 9;
    pub const sidebar_bridge: u64 = sidebar_state_read | renderer_reply_write;
    pub const conversation_state_read: u64 = 1 << 10;
    pub const conversation_bridge: u64 = conversation_state_read | renderer_reply_write;
    pub const conversation_update: u64 = 1 << 11;
    pub const conversation_update_bridge: u64 = conversation_bridge | conversation_update;
    pub const setup_bridge: u64 = setup_state_read | renderer_reply_write;

    /// Families understood by the v1 descriptor. Its decoder refuses an
    /// extended grant so the caller must explicitly select the newer launch.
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

/// The fixed header ends with the v1 reserved word or a scoped setup handle.
/// The one-byte argument length precedes the remaining argument storage.
const header_size: usize = 64;
const arguments_offset: usize = header_size + 1;
const magic: [u8; 4] = *b"ANPG";
/// Format version, then the published size little-endian. A reader checks the
/// size it was compiled against rather than trusting a length it was handed.
const version: [u8; 4] = [1, 0, 0, 1];
const setup_state_version: [u8; 4] = [2, 0, 0, 1];
const setup_completion_version: [u8; 4] = [3, 0, 0, 1];
const appearance_bridge_version: [u8; 4] = [5, 0, 0, 1];
const desktop_bridge_version: [u8; 4] = [6, 0, 0, 1];
const sidebar_bridge_version: [u8; 4] = [7, 0, 0, 1];
const conversation_bridge_version: [u8; 4] = [8, 0, 0, 1];
const conversation_update_version: [u8; 4] = [9, 0, 0, 1];
const setup_bridge_version: [u8; 4] = [4, 0, 0, 1];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum program_startup_error {
    /// The bytes are not a program launch: wrong size, magic, version, or a
    /// reserved or unused byte that is not zero.
    encoding,
    arena,
    edition,
    console,
    services,
    arguments,
    setup_state,
    appearance_state,
    desktop_state,
    sidebar_state,
    conversation_state,
    conversation_update,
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
            || !(minimum_arena_bytes..=maximum_arena_bytes).contains(&arena_length)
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
    /// The one retained edition, when this launch grants bounded file reads.
    /// This handle names no other file and conveys no namespace authority.
    /// The descriptor remains launch data; the kernel's live binding decides
    /// whether a request may actually read the retained source.
    pub const fn edition(&self) -> Option<granted_handle> {
        if self.granted_services & service::file_read != 0 {
            Some(granted_handle {
                value: self.edition_handle,
                family: service::file_read,
            })
        } else {
            None
        }
    }
    /// The console, when this launch granted one.
    ///
    /// `None` is not an error: a program that only computes is a legitimate
    /// launch, and asking it to carry a console it may not use would be the
    /// ambient authority this contract exists to avoid.
    pub const fn console(&self) -> Option<granted_handle> {
        if self.granted_services & service::console_write != 0 && self.console_handle != 0 {
            Some(granted_handle {
                value: self.console_handle,
                family: service::console_write,
            })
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

    /// Read a launch a kernel wrote.
    ///
    /// Every bound is re-checked by handing the decoded words to `try_new`:
    /// the wire form settles the layout and nothing else, so a descriptor that
    /// arrives over the boundary cannot be weaker than one built in process.
    /// `ANRT` is left alone -- a program-bearing launch is a different
    /// contract, not a wider version of the native application's, and sharing
    /// a magic would let a reader accept the wrong one.
    ///
    /// The reserved bytes must be zero. They are the room a later field will
    /// occupy, and admitting a non-zero reserved byte now is what makes adding
    /// that field a silent change in meaning rather than a refusal.
    pub fn decode(bytes: &[u8]) -> Result<Self, program_startup_error> {
        if bytes.len() != program_startup_size
            || bytes[..4] != magic
            || bytes[4..8] != version
            || bytes[56..header_size].iter().any(|byte| *byte != 0)
            || bytes[header_size] as usize > argument_capacity
        {
            return Err(program_startup_error::encoding);
        }
        let length = usize::from(bytes[header_size]);
        // The unused tail of the argument block is zero, so one launch cannot
        // carry bytes a reader never looks at.
        if bytes[arguments_offset + length..]
            .iter()
            .any(|byte| *byte != 0)
        {
            return Err(program_startup_error::encoding);
        }
        let word =
            |offset: usize| u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap());
        Self::try_new(
            word(8),
            word(16),
            word(24),
            word(32),
            word(40),
            word(48),
            &bytes[arguments_offset..arguments_offset + length],
        )
    }

    /// Write a launch for a task to read. Canonical: the same descriptor
    /// always produces the same bytes, so a launch can be compared.
    #[must_use]
    pub fn encode(&self) -> [u8; program_startup_size] {
        let mut bytes = [0; program_startup_size];
        bytes[..4].copy_from_slice(&magic);
        bytes[4..8].copy_from_slice(&version);
        for (offset, value) in [
            (8, self.arena_base),
            (16, self.arena_length),
            (24, self.edition_handle),
            (32, self.edition_length),
            (40, self.console_handle),
            (48, self.granted_services),
        ] {
            bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
        }
        bytes[header_size] = self.arguments_length as u8;
        bytes[arguments_offset..arguments_offset + self.arguments_length]
            .copy_from_slice(self.arguments());
        bytes
    }

    /// Whether this launch admits a family at all.
    ///
    /// The question an interpreter asks before honouring an edition's request,
    /// and the whole of ADR 0093's intersection on this side of the boundary.
    pub const fn grants(&self, family: u64) -> bool {
        family != 0 && family & !service::known == 0 && self.granted_services & family == family
    }
}

/// A task-bound handle for one setup-state snapshot. It has no path, offset
/// selection, or edition-read authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct setup_state_grant(u64);

impl setup_state_grant {
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// Explicit ANPG v2 launch selected by the setup-state vessel and controller.
/// The original program descriptor remains usable with its original service mask.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct setup_state_launch {
    program: program_descriptor,
    state: Option<setup_state_grant>,
}

impl setup_state_launch {
    pub fn try_new(
        program: program_descriptor,
        handle: Option<u64>,
    ) -> Result<Self, program_startup_error> {
        if handle.is_some_and(|handle| {
            handle == 0 || handle == program.edition_handle || handle == program.console_handle
        }) {
            return Err(program_startup_error::setup_state);
        }
        Ok(Self {
            program,
            state: handle.map(setup_state_grant),
        })
    }

    pub const fn program(&self) -> &program_descriptor {
        &self.program
    }

    pub const fn state(&self) -> Option<setup_state_grant> {
        self.state
    }

    pub const fn granted_services(&self) -> u64 {
        self.program.granted_services()
            | if self.state.is_some() {
                service::setup_state_read
            } else {
                0
            }
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, program_startup_error> {
        if bytes.len() != setup_state_startup_size
            || bytes[..4] != magic
            || bytes[4..8] != setup_state_version
        {
            return Err(program_startup_error::encoding);
        }
        let grants = u64::from_le_bytes(bytes[48..56].try_into().unwrap());
        let handle = u64::from_le_bytes(bytes[56..64].try_into().unwrap());
        if (grants & service::setup_state_read != 0) != (handle != 0) {
            return Err(program_startup_error::setup_state);
        }

        // Validate the unchanged descriptor after removing only the extension.
        // Unknown legacy grants, arguments and their padding are still checked.
        let mut original: [u8; program_startup_size] = bytes.try_into().unwrap();
        original[4..8].copy_from_slice(&version);
        original[48..56].copy_from_slice(&(grants & !service::setup_state_read).to_le_bytes());
        original[56..64].fill(0);
        Self::try_new(
            program_descriptor::decode(&original)?,
            (handle != 0).then_some(handle),
        )
    }

    #[must_use]
    pub fn encode(&self) -> [u8; setup_state_startup_size] {
        let mut bytes = self.program.encode();
        bytes[4..8].copy_from_slice(&setup_state_version);
        bytes[48..56].copy_from_slice(&self.granted_services().to_le_bytes());
        let handle = self.state.map_or(0, setup_state_grant::value);
        bytes[56..64].copy_from_slice(&handle.to_le_bytes());
        bytes
    }
}

/// ANPG v3 binds one setup extent and a scoped clock to a task. The common
/// handle identifies the scope. Each operation still requires its own grant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct setup_completion_launch {
    program: program_descriptor,
    state: Option<setup_state_grant>,
    grants: u64,
}

impl setup_completion_launch {
    pub fn try_new(
        program: program_descriptor,
        handle: Option<u64>,
        grants: u64,
    ) -> Result<Self, program_startup_error> {
        if grants & !service::setup_completion != 0 {
            return Err(program_startup_error::services);
        }
        if (grants != 0) != handle.is_some()
            || handle.is_some_and(|handle| {
                handle == 0 || handle == program.edition_handle || handle == program.console_handle
            })
        {
            return Err(program_startup_error::setup_state);
        }
        Ok(Self {
            program,
            state: handle.map(setup_state_grant),
            grants,
        })
    }

    pub const fn program(&self) -> &program_descriptor {
        &self.program
    }

    pub const fn state(&self) -> Option<setup_state_grant> {
        self.state
    }

    pub const fn granted_services(&self) -> u64 {
        self.program.granted_services() | self.grants
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, program_startup_error> {
        if bytes.len() != setup_completion_startup_size
            || bytes[..4] != magic
            || bytes[4..8] != setup_completion_version
        {
            return Err(program_startup_error::encoding);
        }
        let grants = u64::from_le_bytes(bytes[48..56].try_into().unwrap());
        let handle = u64::from_le_bytes(bytes[56..64].try_into().unwrap());

        let mut original: [u8; program_startup_size] = bytes.try_into().unwrap();
        original[4..8].copy_from_slice(&version);
        original[48..56].copy_from_slice(&(grants & !service::setup_completion).to_le_bytes());
        original[56..64].fill(0);
        Self::try_new(
            program_descriptor::decode(&original)?,
            (handle != 0).then_some(handle),
            grants & service::setup_completion,
        )
    }

    #[must_use]
    pub fn encode(&self) -> [u8; setup_completion_startup_size] {
        let mut bytes = self.program.encode();
        bytes[4..8].copy_from_slice(&setup_completion_version);
        bytes[48..56].copy_from_slice(&self.granted_services().to_le_bytes());
        bytes[56..64]
            .copy_from_slice(&self.state.map_or(0, setup_state_grant::value).to_le_bytes());
        bytes
    }
}

/// Opaque scope for one appearance launch. The live binding checks each effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct appearance_state_grant(u64);

impl appearance_state_grant {
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// Opaque scope for one desktop launch. The live binding checks each effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct desktop_state_grant(u64);

impl desktop_state_grant {
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// Opaque scope for one sidebar launch. The live binding checks each effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct sidebar_state_grant(u64);

impl sidebar_state_grant {
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// Opaque scope for one conversation launch. The live binding checks each effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct conversation_state_grant(u64);

impl conversation_state_grant {
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// A separate ANPG v9 scope. Reading a proposal grants no write to storage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct conversation_update_grant(u64);

impl conversation_update_grant {
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// ANPG v4 through v9 share a layout. Each accepts only its own scoped
/// services and the renderer reply grant. None can grant a console.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct bridge_launch<scope> {
    program: program_descriptor,
    state: Option<scope>,
    grants: u64,
}

pub type setup_bridge_launch = bridge_launch<setup_state_grant>;
pub type appearance_bridge_launch = bridge_launch<appearance_state_grant>;
pub type desktop_bridge_launch = bridge_launch<desktop_state_grant>;
pub type sidebar_bridge_launch = bridge_launch<sidebar_state_grant>;
pub type conversation_bridge_launch = bridge_launch<conversation_state_grant>;
pub type conversation_update_launch = bridge_launch<conversation_update_grant>;

impl<scope: Copy> bridge_launch<scope> {
    pub const fn program(&self) -> &program_descriptor {
        &self.program
    }

    pub const fn state(&self) -> Option<scope> {
        self.state
    }

    pub const fn granted_services(&self) -> u64 {
        self.program.granted_services() | self.grants
    }
}

fn validate_bridge(
    program: &program_descriptor,
    handle: Option<u64>,
    grants: u64,
    allowed: u64,
    error: program_startup_error,
) -> Result<(), program_startup_error> {
    if program.granted_services() != service::file_read || grants & !allowed != 0 {
        return Err(program_startup_error::services);
    }
    if (grants != 0) != handle.is_some()
        || handle.is_some_and(|handle| handle == 0 || handle == program.edition_handle)
    {
        return Err(error);
    }
    Ok(())
}

fn decode_bridge(
    bytes: &[u8],
    format: [u8; 4],
    allowed: u64,
    error: program_startup_error,
) -> Result<(program_descriptor, Option<u64>, u64), program_startup_error> {
    if bytes.len() != program_startup_size || bytes[..4] != magic || bytes[4..8] != format {
        return Err(program_startup_error::encoding);
    }
    let grants = u64::from_le_bytes(bytes[48..56].try_into().unwrap());
    let handle = u64::from_le_bytes(bytes[56..64].try_into().unwrap());
    let mut original: [u8; program_startup_size] = bytes.try_into().unwrap();
    original[4..8].copy_from_slice(&version);
    original[48..56].copy_from_slice(&(grants & !allowed).to_le_bytes());
    original[56..64].fill(0);
    let program = program_descriptor::decode(&original)?;
    let handle = (handle != 0).then_some(handle);
    let grants = grants & allowed;
    validate_bridge(&program, handle, grants, allowed, error)?;
    Ok((program, handle, grants))
}

// An update must read both inputs or neither. The reply-only launch
// proves that admission fails before requesting either snapshot.
fn validate_update(program: &program_descriptor, grants: u64) -> Result<(), program_startup_error> {
    if !matches!(
        grants,
        service::renderer_reply_write | service::conversation_update_bridge
    ) {
        return Err(program_startup_error::services);
    }
    let expected = if cfg!(feature = "native_renderer_baseline") {
        crate::renderer_bridge::save_arguments
    } else {
        crate::renderer_bridge::persistence_arguments
    };
    if program.arguments() != expected {
        return Err(program_startup_error::arguments);
    }
    Ok(())
}

macro_rules! bridge_format {
    ($scope:ident, $format:ident, $allowed:ident, $error:ident $(, $validate:ident)?) => {
        impl bridge_launch<$scope> {
            pub fn try_new(
                program: program_descriptor,
                handle: Option<u64>,
                grants: u64,
            ) -> Result<Self, program_startup_error> {
                validate_bridge(
                    &program,
                    handle,
                    grants,
                    service::$allowed,
                    program_startup_error::$error,
                )?;
                $($validate(&program, grants)?;)?
                Ok(Self {
                    program,
                    state: handle.map($scope),
                    grants,
                })
            }

            pub fn decode(bytes: &[u8]) -> Result<Self, program_startup_error> {
                let (program, handle, grants) = decode_bridge(
                    bytes,
                    $format,
                    service::$allowed,
                    program_startup_error::$error,
                )?;
                $($validate(&program, grants)?;)?
                Ok(Self {
                    program,
                    state: handle.map($scope),
                    grants,
                })
            }

            #[must_use]
            pub fn encode(&self) -> [u8; program_startup_size] {
                let mut bytes = self.program.encode();
                bytes[4..8].copy_from_slice(&$format);
                bytes[48..56].copy_from_slice(&self.granted_services().to_le_bytes());
                bytes[56..64].copy_from_slice(&self.state.map_or(0, $scope::value).to_le_bytes());
                bytes
            }
        }
    };
}

bridge_format!(
    setup_state_grant,
    setup_bridge_version,
    setup_bridge,
    setup_state
);
bridge_format!(
    appearance_state_grant,
    appearance_bridge_version,
    appearance_bridge,
    appearance_state
);
bridge_format!(
    desktop_state_grant,
    desktop_bridge_version,
    desktop_bridge,
    desktop_state
);
bridge_format!(
    sidebar_state_grant,
    sidebar_bridge_version,
    sidebar_bridge,
    sidebar_state
);
bridge_format!(
    conversation_state_grant,
    conversation_bridge_version,
    conversation_bridge,
    conversation_state
);
bridge_format!(
    conversation_update_grant,
    conversation_update_version,
    conversation_update_bridge,
    conversation_update,
    validate_update
);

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
    fn appearance_bridge_is_independent_of_setup_storage_and_console() {
        let program = program_descriptor::try_new(
            base,
            minimum_arena_bytes,
            7,
            23459,
            0,
            service::file_read,
            b"fuel=4096",
        )
        .unwrap();
        for grants in [
            0,
            service::appearance_state_read,
            service::renderer_reply_write,
            service::appearance_bridge,
        ] {
            let handle = (grants != 0).then_some(11);
            let launch = appearance_bridge_launch::try_new(program, handle, grants).unwrap();
            let bytes = launch.encode();
            assert_eq!(bytes[4..8], [5, 0, 0, 1]);
            assert_eq!(appearance_bridge_launch::decode(&bytes), Ok(launch));
            assert_eq!(launch.granted_services(), service::file_read | grants);
            assert_eq!(launch.state().map(appearance_state_grant::value), handle);
            assert!(setup_bridge_launch::decode(&bytes).is_err());
            assert!(setup_completion_launch::decode(&bytes).is_err());
            assert!(setup_state_launch::decode(&bytes).is_err());
            assert!(program_descriptor::decode(&bytes).is_err());
        }
        for handle in [None, Some(0), Some(7)] {
            assert_eq!(
                appearance_bridge_launch::try_new(program, handle, service::appearance_bridge),
                Err(program_startup_error::appearance_state)
            );
        }
        let legacy =
            setup_bridge_launch::try_new(program, Some(11), service::setup_bridge).unwrap();
        let mut forged = legacy.encode();
        assert!(appearance_bridge_launch::decode(&forged).is_err());
        forged[4..8].copy_from_slice(&appearance_bridge_version);
        for grant in [
            service::setup_state_read,
            service::setup_state_write,
            service::setup_clock_read,
            service::console_write,
            service::clock_read,
            1 << 63,
        ] {
            let mask = service::file_read | service::appearance_bridge | grant;
            forged[48..56].copy_from_slice(&mask.to_le_bytes());
            assert!(appearance_bridge_launch::decode(&forged).is_err());
        }
        assert!(
            setup_bridge_launch::try_new(program, Some(11), service::appearance_state_read)
                .is_err()
        );
    }

    #[test]
    fn desktop_bridge_grants_are_distinct_and_bound_to_one_handle() {
        let program = program_descriptor::try_new(
            base,
            minimum_arena_bytes,
            7,
            176_577,
            0,
            service::file_read,
            b"fuel=65536",
        )
        .unwrap();
        for grants in [
            0,
            service::desktop_state_read,
            service::renderer_reply_write,
            service::desktop_bridge,
        ] {
            let handle = (grants != 0).then_some(11);
            let launch = desktop_bridge_launch::try_new(program, handle, grants).unwrap();
            let bytes = launch.encode();
            assert_eq!(&bytes[..8], b"ANPG\x06\x00\x00\x01");
            assert_eq!(desktop_bridge_launch::decode(&bytes), Ok(launch));
            assert_eq!(launch.granted_services(), service::file_read | grants);
            assert_eq!(launch.state().map(desktop_state_grant::value), handle);
            assert!(program_descriptor::decode(&bytes).is_err());
            assert!(setup_bridge_launch::decode(&bytes).is_err());
            assert!(appearance_bridge_launch::decode(&bytes).is_err());
        }
        for handle in [None, Some(0), Some(7)] {
            assert_eq!(
                desktop_bridge_launch::try_new(program, handle, service::desktop_bridge),
                Err(program_startup_error::desktop_state)
            );
        }
        let mut bytes = desktop_bridge_launch::try_new(program, Some(11), service::desktop_bridge)
            .unwrap()
            .encode();
        for wrong_grant in [
            service::appearance_state_read,
            service::setup_state_read,
            service::console_write,
        ] {
            let grants = service::file_read | service::desktop_bridge | wrong_grant;
            bytes[48..56].copy_from_slice(&grants.to_le_bytes());
            assert!(desktop_bridge_launch::decode(&bytes).is_err());
        }
    }

    #[test]
    fn sidebar_launch_separates_the_edition_and_scoped_grants() {
        let program = program_descriptor::try_new(
            base,
            minimum_arena_bytes,
            7,
            111_616,
            0,
            service::file_read,
            b"fuel=65536",
        )
        .unwrap();
        for grants in [
            0,
            service::sidebar_state_read,
            service::renderer_reply_write,
            service::sidebar_bridge,
        ] {
            let handle = (grants != 0).then_some(11);
            let launch = sidebar_bridge_launch::try_new(program, handle, grants).unwrap();
            let bytes = launch.encode();
            assert_eq!(&bytes[..8], b"ANPG\x07\x00\x00\x01");
            assert_eq!(sidebar_bridge_launch::decode(&bytes), Ok(launch));
            assert_eq!(launch.granted_services(), service::file_read | grants);
            assert_eq!(launch.state().map(sidebar_state_grant::value), handle);
            assert!(program_descriptor::decode(&bytes).is_err());
            assert!(setup_bridge_launch::decode(&bytes).is_err());
            assert!(appearance_bridge_launch::decode(&bytes).is_err());
            assert!(desktop_bridge_launch::decode(&bytes).is_err());
        }
        for handle in [None, Some(0), Some(7)] {
            assert_eq!(
                sidebar_bridge_launch::try_new(program, handle, service::sidebar_bridge),
                Err(program_startup_error::sidebar_state),
            );
        }
        let mut bytes = sidebar_bridge_launch::try_new(program, Some(11), service::sidebar_bridge)
            .unwrap()
            .encode();
        assert_eq!(&bytes[48..56], &578u64.to_le_bytes());
        assert_eq!(&bytes[56..64], &11u64.to_le_bytes());
        for extra in [
            service::appearance_state_read,
            service::setup_state_read,
            service::desktop_state_read,
            service::console_write,
            service::clock_read,
            service::setup_state_write,
            1 << 10,
        ] {
            let grants = service::file_read | service::sidebar_bridge | extra;
            bytes[48..56].copy_from_slice(&grants.to_le_bytes());
            assert!(sidebar_bridge_launch::decode(&bytes).is_err());
        }
    }

    #[test]
    fn conversation_launch_binds_only_its_own_read_and_reply() {
        let program = program_descriptor::try_new(
            base,
            minimum_arena_bytes,
            7,
            53_521,
            0,
            service::file_read,
            crate::renderer_bridge::conversation_arguments,
        )
        .unwrap();
        for grants in [
            0,
            service::conversation_state_read,
            service::renderer_reply_write,
            service::conversation_bridge,
        ] {
            let handle = (grants != 0).then_some(11);
            let launch = conversation_bridge_launch::try_new(program, handle, grants).unwrap();
            let bytes = launch.encode();
            assert_eq!(&bytes[..8], b"ANPG\x08\x00\x00\x01");
            assert_eq!(conversation_bridge_launch::decode(&bytes), Ok(launch));
            assert_eq!(launch.granted_services(), service::file_read | grants);
            assert_eq!(launch.state().map(conversation_state_grant::value), handle);
            assert!(program_descriptor::decode(&bytes).is_err());
            assert!(setup_bridge_launch::decode(&bytes).is_err());
            assert!(appearance_bridge_launch::decode(&bytes).is_err());
            assert!(desktop_bridge_launch::decode(&bytes).is_err());
            assert!(sidebar_bridge_launch::decode(&bytes).is_err());
        }
        let mut bytes =
            conversation_bridge_launch::try_new(program, Some(11), service::conversation_bridge)
                .unwrap()
                .encode();
        assert_eq!(&bytes[48..56], &1090u64.to_le_bytes());
        assert_eq!(&bytes[56..64], &11u64.to_le_bytes());
        for handle in [None, Some(0), Some(7)] {
            assert_eq!(
                conversation_bridge_launch::try_new(program, handle, service::conversation_bridge),
                Err(program_startup_error::conversation_state)
            );
            let mut altered = bytes;
            altered[56..64].copy_from_slice(&handle.unwrap_or_default().to_le_bytes());
            assert_eq!(
                conversation_bridge_launch::decode(&altered),
                Err(program_startup_error::conversation_state)
            );
        }
        for bit in 0..64 {
            let extra = 1 << bit;
            if extra & (service::conversation_bridge | service::file_read) == 0 {
                let mask = service::file_read | service::conversation_bridge | extra;
                bytes[48..56].copy_from_slice(&mask.to_le_bytes());
                assert!(conversation_bridge_launch::decode(&bytes).is_err());
            }
        }
    }

    #[test]
    fn update_launch_only_pairs_both_inputs_with_the_selected_reply() {
        let descriptor = |arguments: &[u8]| {
            program_descriptor::try_new(
                base,
                minimum_arena_bytes,
                7,
                53_521,
                0,
                service::file_read,
                arguments,
            )
            .unwrap()
        };
        let program = descriptor(if cfg!(feature = "native_renderer_baseline") {
            crate::renderer_bridge::save_arguments
        } else {
            crate::renderer_bridge::persistence_arguments
        });
        let all = service::conversation_update_bridge;
        let handle = Some(11);
        let update = conversation_update_launch::try_new(program, handle, all).unwrap();
        let mut bytes = update.encode();
        assert_eq!(&bytes[..8], b"ANPG\x09\x00\x00\x01");
        assert_eq!(&bytes[48..56], &3138u64.to_le_bytes());
        assert_eq!(update.state().unwrap().value(), 11);
        assert!(conversation_bridge_launch::decode(&bytes).is_err());
        let load =
            conversation_bridge_launch::try_new(program, handle, service::conversation_bridge)
                .unwrap();
        assert!(conversation_update_launch::decode(&load.encode()).is_err());
        for invalid in [None, Some(0), Some(7)] {
            assert!(conversation_update_launch::try_new(program, invalid, all).is_err());
            bytes[56..64].copy_from_slice(&invalid.unwrap_or_default().to_le_bytes());
            assert!(conversation_update_launch::decode(&bytes).is_err());
        }
        bytes = update.encode();
        for mask in 0..1u64 << 12 {
            let granted = mask & !service::file_read;
            let ok = granted == all || granted == service::renderer_reply_write;
            let created = conversation_update_launch::try_new(program, handle, granted);
            assert_eq!(created.is_ok(), ok);
            bytes[48..56].copy_from_slice(&mask.to_le_bytes());
            let decoded = conversation_update_launch::decode(&bytes);
            if mask & service::file_read == 0 {
                assert!(decoded.is_err());
            } else {
                assert_eq!(decoded.is_ok(), ok);
                if ok {
                    assert_eq!(decoded, created);
                }
            }
        }
        let v3 = descriptor(crate::renderer_bridge::conversation_arguments);
        assert_eq!(
            conversation_update_launch::try_new(v3, handle, all),
            Err(program_startup_error::arguments)
        );
        bytes = update.encode();
        bytes[arguments_offset..].copy_from_slice(&v3.encode()[arguments_offset..]);
        assert_eq!(
            conversation_update_launch::decode(&bytes),
            Err(program_startup_error::arguments)
        );
    }

    #[test]
    fn setup_bridge_launch_seals_the_read_only_and_reply_grants() {
        let program = program_descriptor::try_new(
            base,
            minimum_arena_bytes,
            7,
            334,
            0,
            service::file_read,
            b"fuel=2048",
        )
        .unwrap();
        for grants in [
            0,
            service::setup_state_read,
            service::renderer_reply_write,
            service::setup_bridge,
        ] {
            let handle = (grants != 0).then_some(11);
            let launch = setup_bridge_launch::try_new(program, handle, grants).unwrap();
            let bytes = launch.encode();
            assert_eq!(setup_bridge_launch::decode(&bytes), Ok(launch));
            assert_eq!(launch.granted_services(), service::file_read | grants);
            assert_eq!(*launch.program(), program);
            assert_eq!(launch.state().map(setup_state_grant::value), handle);
            assert!(program_descriptor::decode(&bytes).is_err());
            assert!(setup_state_launch::decode(&bytes).is_err());
            assert!(setup_completion_launch::decode(&bytes).is_err());
        }
        assert!(setup_bridge_launch::decode(&program.encode()).is_err());
        assert!(
            setup_bridge_launch::decode(
                &setup_state_launch::try_new(program, Some(11))
                    .unwrap()
                    .encode()
            )
            .is_err()
        );
        for grant in [
            service::console_write,
            service::clock_read,
            service::setup_state_write,
            service::setup_clock_read,
            1 << 63,
        ] {
            assert_eq!(
                setup_bridge_launch::try_new(program, Some(11), grant),
                Err(program_startup_error::services)
            );
        }
        assert_eq!(
            setup_bridge_launch::try_new(valid(), Some(11), service::setup_bridge),
            Err(program_startup_error::services)
        );
        for handle in [None, Some(0), Some(7)] {
            assert_eq!(
                setup_bridge_launch::try_new(program, handle, service::renderer_reply_write),
                Err(program_startup_error::setup_state)
            );
        }
        let mut forged = setup_bridge_launch::try_new(program, Some(11), service::setup_bridge)
            .unwrap()
            .encode();
        let clock = service::file_read | service::setup_bridge | service::clock_read;
        forged[48..56].copy_from_slice(&clock.to_le_bytes());
        assert_eq!(
            setup_bridge_launch::decode(&forged),
            Err(program_startup_error::services)
        );
    }

    #[test]
    fn setup_completion_launch_keeps_grants_independent_and_old_versions_sealed() {
        let program = valid();
        for step in 0..=7 {
            let grants = step << 3;
            let handle = (grants != 0).then_some(11);
            let launch = setup_completion_launch::try_new(program, handle, grants).unwrap();
            let encoded = launch.encode();
            let decoded = setup_completion_launch::decode(&encoded).unwrap();
            assert_eq!(decoded, launch);
            assert_eq!(decoded.granted_services(), service::console_write | grants);
            assert_eq!(decoded.state().map(setup_state_grant::value), handle);
            assert_eq!(decoded.program(), &program);
            assert!(program_descriptor::decode(&encoded).is_err());
            assert!(setup_state_launch::decode(&encoded).is_err());
        }
        assert!(setup_completion_launch::decode(&program.encode()).is_err());
        for handle in [Some(0), Some(7), Some(9), None] {
            assert_eq!(
                setup_completion_launch::try_new(program, handle, service::setup_state_write),
                Err(program_startup_error::setup_state)
            );
        }
        assert_eq!(
            setup_completion_launch::try_new(program, Some(11), 0),
            Err(program_startup_error::setup_state)
        );
        assert_eq!(
            setup_completion_launch::try_new(program, Some(11), service::file_read),
            Err(program_startup_error::services)
        );
        let mut bytes =
            setup_completion_launch::try_new(program, Some(11), service::setup_clock_read)
                .unwrap()
                .encode();
        bytes[56..64].fill(0);
        assert_eq!(
            setup_completion_launch::decode(&bytes),
            Err(program_startup_error::setup_state)
        );
    }

    #[test]
    fn setup_state_launch_round_trips_without_widening_v1() {
        let program = valid();
        for handle in [None, Some(11)] {
            let launch = setup_state_launch::try_new(program, handle).unwrap();
            let encoded = launch.encode();
            let decoded = setup_state_launch::decode(&encoded).unwrap();
            assert_eq!(decoded, launch);
            assert_eq!(decoded.program(), &program);
            assert_eq!(decoded.state().map(setup_state_grant::value), handle);
            assert_eq!(
                decoded.granted_services(),
                service::console_write
                    | if handle.is_some() {
                        service::setup_state_read
                    } else {
                        0
                    }
            );
            assert!(program_descriptor::decode(&encoded).is_err());
        }
        assert!(setup_state_launch::decode(&program.encode()).is_err());
        let mut forged_v1 = program.encode();
        forged_v1[48..56]
            .copy_from_slice(&(service::console_write | service::setup_state_read).to_le_bytes());
        assert_eq!(
            program_descriptor::decode(&forged_v1),
            Err(program_startup_error::services)
        );
    }

    #[test]
    fn setup_state_launch_refuses_mismatched_and_shared_handles() {
        let program = valid();
        for handle in [0, 7, 9] {
            assert_eq!(
                setup_state_launch::try_new(program, Some(handle)),
                Err(program_startup_error::setup_state)
            );
        }
        let mut encoded = setup_state_launch::try_new(program, Some(11))
            .unwrap()
            .encode();
        for forged_handle in [0u64, 7, 9] {
            encoded[56..64].copy_from_slice(&forged_handle.to_le_bytes());
            assert_eq!(
                setup_state_launch::decode(&encoded),
                Err(program_startup_error::setup_state)
            );
        }
        encoded[56..64].copy_from_slice(&11u64.to_le_bytes());
        encoded[48..56].copy_from_slice(&service::console_write.to_le_bytes());
        assert_eq!(
            setup_state_launch::decode(&encoded),
            Err(program_startup_error::setup_state)
        );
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
        for length in [
            0,
            4096,
            minimum_arena_bytes - 4096,
            maximum_arena_bytes + 4096,
        ] {
            assert_eq!(
                program_descriptor::try_new(base, length, 7, 334, 9, service::console_write, b""),
                Err(program_startup_error::arena),
                "{length} is outside it"
            );
        }
        // Still page-aligned at both ends.
        assert_eq!(
            program_descriptor::try_new(
                base + 1,
                minimum_arena_bytes,
                7,
                334,
                9,
                service::console_write,
                b""
            ),
            Err(program_startup_error::arena)
        );
        assert_eq!(
            program_descriptor::try_new(
                base,
                minimum_arena_bytes + 1,
                7,
                334,
                9,
                service::console_write,
                b""
            ),
            Err(program_startup_error::arena)
        );
    }

    #[test]
    fn an_edition_must_exist_and_be_bounded() {
        for (handle, length) in [(0, 334), (7, 0), (7, maximum_edition_bytes + 1)] {
            assert_eq!(
                program_descriptor::try_new(
                    base,
                    minimum_arena_bytes,
                    handle,
                    length,
                    9,
                    service::console_write,
                    b""
                ),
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
            program_descriptor::try_new(
                base,
                minimum_arena_bytes,
                7,
                334,
                0,
                service::console_write,
                b""
            ),
            Err(program_startup_error::console)
        );
        // Granting nothing at all is a legitimate launch: a program that only
        // computes needs no services.
        assert!(program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 0, 0, b"").is_ok());
    }

    #[test]
    fn the_edition_and_the_console_are_not_the_same_handle() {
        assert_eq!(
            program_descriptor::try_new(
                base,
                minimum_arena_bytes,
                7,
                334,
                7,
                service::console_write,
                b""
            ),
            Err(program_startup_error::console)
        );
    }

    #[test]
    fn an_unknown_service_bit_is_refused_rather_than_ignored() {
        // A descriptor written against a newer vocabulary must fail loudly on
        // an older runtime, not quietly lose the grant it was counting on.
        assert_eq!(
            program_descriptor::try_new(
                base,
                minimum_arena_bytes,
                7,
                334,
                9,
                service::known | 1 << 63,
                b""
            ),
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
            base,
            minimum_arena_bytes,
            7,
            334,
            9,
            service::console_write | service::clock_read,
            b"",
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
            program_descriptor::try_new(
                base,
                minimum_arena_bytes,
                7,
                334,
                9,
                service::console_write,
                &[b'a'; argument_capacity + 1]
            ),
            Err(program_startup_error::arguments)
        );
        // A NUL separates arguments; anything else outside printable ASCII is
        // refused, because a launch value reaches logs and screens.
        assert_eq!(
            program_descriptor::try_new(
                base,
                minimum_arena_bytes,
                7,
                334,
                9,
                service::console_write,
                b"ok\x07bell"
            ),
            Err(program_startup_error::arguments)
        );
        assert!(
            program_descriptor::try_new(
                base,
                minimum_arena_bytes,
                7,
                334,
                9,
                service::console_write,
                b""
            )
            .is_ok()
        );
    }

    #[test]
    fn a_launch_round_trips_through_its_wire_form() {
        let descriptor = valid();
        let bytes = descriptor.encode();
        assert_eq!(bytes.len(), program_startup_size);
        assert_eq!(&bytes[..4], b"ANPG", "a program launch is not an ANRT one");
        let read = program_descriptor::decode(&bytes).expect("canonical bytes decode");
        assert_eq!(read, descriptor);
        assert_eq!(read.encode(), bytes, "encoding is canonical");
        // The grant survives the boundary, which is the whole point: a ceiling
        // that cannot be delivered is not a ceiling.
        assert!(read.grants(service::console_write));
        assert!(read.console().is_some());
        assert_eq!(read.arguments(), b"scanner-cli\0--quiet");
    }

    #[test]
    fn a_launch_with_no_console_round_trips_as_one() {
        let quiet = program_descriptor::try_new(base, minimum_arena_bytes, 7, 334, 0, 0, b"")
            .expect("a program that only computes is a legitimate launch");
        let read = program_descriptor::decode(&quiet.encode()).expect("decodes");
        assert_eq!(read, quiet);
        assert!(read.console().is_none());
        assert!(read.arguments().is_empty());
    }

    #[test]
    fn every_truncation_and_reserved_encoding_is_rejected() {
        let bytes = valid().encode();
        // A short read is not a launch. Nothing shorter may be accepted by
        // reading only the part that arrived.
        for length in 0..program_startup_size {
            assert_eq!(
                program_descriptor::decode(&bytes[..length]),
                Err(program_startup_error::encoding),
                "a {length}-byte launch must be refused"
            );
        }
        let mut longer = [0u8; program_startup_size + 1];
        longer[..program_startup_size].copy_from_slice(&bytes);
        assert_eq!(
            program_descriptor::decode(&longer),
            Err(program_startup_error::encoding)
        );

        for offset in 0..8 {
            let mut wrong = bytes;
            wrong[offset] ^= 0xff;
            assert_eq!(
                program_descriptor::decode(&wrong),
                Err(program_startup_error::encoding),
                "a changed magic or version byte at {offset} must be refused"
            );
        }

        // Reserved bytes are the room a later field will take. Admitting a
        // non-zero one now would make adding that field a silent change in
        // meaning instead of a refusal.
        for offset in 56..64 {
            let mut used = bytes;
            used[offset] = 1;
            assert_eq!(
                program_descriptor::decode(&used),
                Err(program_startup_error::encoding),
                "a reserved byte in use at {offset} must be refused"
            );
        }

        // The unused tail of the argument block carries nothing, so one launch
        // cannot smuggle bytes a reader never looks at.
        let mut smuggled = bytes;
        smuggled[program_startup_size - 1] = b'x';
        assert_eq!(
            program_descriptor::decode(&smuggled),
            Err(program_startup_error::encoding)
        );

        let mut overlong = bytes;
        overlong[64] = argument_capacity as u8 + 1;
        assert_eq!(
            program_descriptor::decode(&overlong),
            Err(program_startup_error::encoding)
        );
    }

    #[test]
    fn the_wire_form_cannot_state_what_try_new_refuses() {
        // decode delegates every bound to try_new, so a descriptor that
        // arrives over the boundary is exactly as checked as one built here.
        let mut unpaired = valid().encode();
        unpaired[40..48].copy_from_slice(&0u64.to_le_bytes());
        assert_eq!(
            program_descriptor::decode(&unpaired),
            Err(program_startup_error::console),
            "a console grant without its handle must not survive decoding"
        );

        let mut unknown = valid().encode();
        unknown[48..56].copy_from_slice(&(service::known + 1).to_le_bytes());
        assert_eq!(
            program_descriptor::decode(&unknown),
            Err(program_startup_error::services),
            "a newer vocabulary must fail loudly on an older runtime"
        );

        let mut unaligned = valid().encode();
        unaligned[8..16].copy_from_slice(&(base + 1).to_le_bytes());
        assert_eq!(
            program_descriptor::decode(&unaligned),
            Err(program_startup_error::arena)
        );

        let mut aliased = valid().encode();
        aliased[40..48].copy_from_slice(&7u64.to_le_bytes());
        assert_eq!(
            program_descriptor::decode(&aliased),
            Err(program_startup_error::console),
            "the edition and the console must stay separate handles"
        );

        let mut controlled = valid().encode();
        controlled[arguments_offset] = 0x1b;
        assert_eq!(
            program_descriptor::decode(&controlled),
            Err(program_startup_error::arguments)
        );
    }

    #[test]
    fn the_argument_block_is_exactly_what_the_size_leaves() {
        assert_eq!(arguments_offset + argument_capacity, program_startup_size);
        let full = [b'a'; argument_capacity];
        let descriptor = program_descriptor::try_new(
            base,
            minimum_arena_bytes,
            7,
            334,
            9,
            service::console_write,
            &full,
        )
        .expect("a full argument block is admissible");
        let read = program_descriptor::decode(&descriptor.encode()).expect("decodes");
        assert_eq!(read.arguments(), &full[..]);
    }

    #[test]
    fn the_descriptor_fits_the_size_this_contract_publishes() {
        assert!(core::mem::size_of::<program_descriptor>() <= program_startup_size);
    }

    #[test]
    fn edition_metadata_requires_an_explicit_file_read_grant() {
        let ungranted = valid();
        assert_eq!(ungranted.edition_handle(), 7);
        assert_eq!(ungranted.edition(), None);
        let granted = program_descriptor::try_new(
            base,
            minimum_arena_bytes,
            7,
            4097,
            9,
            service::console_write | service::file_read,
            b"",
        )
        .unwrap();
        let decoded = program_descriptor::decode(&granted.encode()).unwrap();
        let edition = decoded.edition().unwrap();
        assert_eq!(edition.raw(), 7);
        assert_eq!(edition.family(), service::file_read);
        assert_ne!(edition, decoded.console().unwrap());
        assert_eq!(granted.encode().len(), program_startup_size);
    }
}
