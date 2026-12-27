//! Correlated setup and preference requests over the opt-in guest bridge.
//!
//! A request names a method and carries no task, storage or console grants.
//! The guest chooses the scoped service after validating the session frame.

pub const ready: [u8; 8] = *b"ANMRDY01";
pub const request_bytes: usize = 24;
pub const maximum_body_bytes: usize = 256;
const reply_header: usize = 24;
pub const reply_bytes: usize = reply_header + maximum_body_bytes;
/// A version-2 session uses one fixed reply width for every method and status.
pub const maximum_wide_body_bytes: usize = 512;
pub const wide_reply_bytes: usize = reply_header + maximum_wide_body_bytes;
/// Version 3 transmits a checked header and exactly the declared body.
pub const extended_reply_header_bytes: usize = reply_header;
pub const maximum_extended_body_bytes: usize = 2048;
/// Only the controller supplies this exact argument block to a selected task.
pub const extended_arguments: &[u8] = b"fuel=65536\0reply=2048";
/// Conversation loads in version 3 use a smaller instruction budget.
pub const conversation_arguments: &[u8] = b"fuel=4096\0reply=2048";
/// Only version-4 loads and saves use the rest of the staging page.
pub const maximum_persistence_body_bytes: usize = 3072;
pub const persistence_arguments: &[u8] = b"fuel=4096\0reply=3072";
/// Only an explicitly negotiated v5 session accepts the larger bound.
pub const maximum_baseline_body_bytes: usize = 16 * 1024;
pub const save_arguments: &[u8] = b"fuel=524288\0reply=16363";
pub const baseline_arguments: &[u8] = b"fuel=4096\0reply=16384";
#[cfg(feature = "native_renderer_baseline")]
pub use {
    baseline_arguments as selected_arguments, maximum_baseline_body_bytes as selected_body_bytes,
};
#[cfg(not(feature = "native_renderer_baseline"))]
pub use {
    maximum_persistence_body_bytes as selected_body_bytes,
    persistence_arguments as selected_arguments,
};
pub const setup_get: u32 = 1;
pub const appearance_get: u32 = 2;
pub const desktop_get: u32 = 3;
pub const sidebar_load: u32 = 4;
pub const conversation_load: u32 = 5;
pub const conversation_save: u32 = 6;
/// A bodyless v5 request waits for one local keyboard draft submission.
/// It conveys no keystrokes, update data, thread selector or disk address.
pub const edit_draft: u32 = 7;
/// A bodyless v5 request permits a keyboard draft save or a local user
/// message. No prompt, identity, assistant response or dispatch grant.
pub const compose_message: u32 = 8;
/// A keyboard post can request one immediate completion. A draft cannot.
pub const compose_turn: u32 = 9;
/// Plain UTF-8 completion, or an empty body to report a failed model call.
pub const assistant_reply: u32 = 10;
pub const maximum_assistant_bytes: usize = 2048;
/// Arm a keyboard post that authorizes only the streaming reply route.
pub const compose_stream: u32 = 11;
/// Bodyless request for one bounded, acknowledged sequence of preview records.
pub const assistant_stream: u32 = 12;
/// A fresh bodyless v5 request can renew the frame allowance in place.
pub const renew_session: u32 = 13;
/// Let the local keyboard create or rename a conversation, edit or stream.
pub const manage_chat: u32 = 14;
/// Manage the current page or request a neighboring page by local keyboard.
pub const history_chat: u32 = 15;
/// Page-aware editing with explicit continuation of the selected chat.
pub const thread_chat: u32 = 16;
/// The original document plus 24 independent histories on the same disk.
pub const history_pages: usize = 25;
/// A finite lifetime bounds cumulative launch handles and device counters.
pub const maximum_renewals: usize = u16::MAX as usize;

#[cfg(feature = "native_renderer_baseline")]
pub mod stream;
/// Negotiate repeated requests as the first frame on the bridge.
pub const open_session: u32 = 0xffff_fffe;
/// End a negotiated session after acknowledging this request.
pub const close_session: u32 = 0xffff_ffff;
/// Frames per allowance, including renewal, malformed and stale frames.
pub const session_frame_limit: usize = 8;

const request_magic: &[u8; 8] = b"ANMRQ001";
const reply_magic: &[u8; 8] = b"ANMRS001";
const version: u16 = 1;
const wide_version: u16 = 2;
const extended_version: u16 = 3;
const persistence_version: u16 = 4;
const baseline_version: u16 = 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum error {
    encoding,
    identity,
    method,
    status,
    body,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct request {
    id: u64,
    method: u32,
}

impl request {
    pub const fn try_new(id: u64, method: u32) -> Result<Self, error> {
        if id == 0 {
            return Err(error::identity);
        }
        if method == 0 {
            return Err(error::method);
        }
        Ok(Self { id, method })
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, error> {
        Self::decode_for(bytes, version)
    }

    pub fn decode_v2(bytes: &[u8]) -> Result<Self, error> {
        Self::decode_for(bytes, wide_version)
    }

    pub fn decode_v3(bytes: &[u8]) -> Result<Self, error> {
        Self::decode_for(bytes, extended_version)
    }

    /// After v4 negotiation, consume the entire bounded frame even if its
    /// magic, version, method or ID is invalid. Only `decode_v4` accepts it.
    pub fn frame_length_v4(header: &[u8]) -> Result<usize, error> {
        Self::framed_length(header, maximum_persistence_body_bytes)
    }

    pub fn frame_length_v5(header: &[u8]) -> Result<usize, error> {
        Self::framed_length(header, maximum_baseline_body_bytes)
    }

    fn framed_length(header: &[u8], maximum: usize) -> Result<usize, error> {
        if header.len() != request_bytes {
            return Err(error::encoding);
        }
        let width = usize::from(u16::from_le_bytes(header[10..12].try_into().unwrap()));
        if !(request_bytes..=request_bytes + maximum).contains(&width) {
            return Err(error::body);
        }
        Ok(width)
    }

    /// The proposal stays in the caller's buffer immediately after the header.
    pub fn decode_v4(bytes: &[u8]) -> Result<Self, error> {
        Self::decode_proposal(bytes, persistence_version, maximum_persistence_body_bytes)
    }

    pub fn decode_v5(bytes: &[u8]) -> Result<Self, error> {
        Self::decode_proposal(bytes, baseline_version, maximum_baseline_body_bytes)
    }

    fn decode_proposal(bytes: &[u8], protocol: u16, maximum: usize) -> Result<Self, error> {
        let header = bytes.get(..request_bytes).ok_or(error::encoding)?;
        if Self::framed_length(header, maximum)? != bytes.len()
            || &header[..8] != request_magic
            || header[8..10] != protocol.to_le_bytes()
        {
            return Err(error::encoding);
        }
        let request = Self::decode_fields(header)?;
        request.validate_body(bytes.len() - request_bytes, maximum)?;
        Ok(request)
    }

    fn validate_body(self, length: usize, maximum: usize) -> Result<(), error> {
        let valid = match self.method {
            conversation_save => (1..=maximum).contains(&length),
            assistant_reply if maximum == maximum_baseline_body_bytes => {
                length <= maximum_assistant_bytes
            }
            _ => length == 0,
        };
        if !valid {
            return Err(error::body);
        }
        Ok(())
    }

    fn decode_for(bytes: &[u8], expected_version: u16) -> Result<Self, error> {
        if expected_version == baseline_version {
            return Self::decode_v5(bytes);
        }
        if expected_version == persistence_version {
            return Self::decode_v4(bytes);
        }
        if !valid_header(bytes, request_magic, request_bytes, expected_version) {
            return Err(error::encoding);
        }
        Self::decode_fields(bytes)
    }

    fn decode_fields(bytes: &[u8]) -> Result<Self, error> {
        let method = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
        let id = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
        Self::try_new(id, method)
    }

    pub fn encode(self) -> [u8; request_bytes] {
        self.encode_for(version)
    }

    pub fn encode_v2(self) -> [u8; request_bytes] {
        self.encode_for(wide_version)
    }

    pub fn encode_v3(self) -> [u8; request_bytes] {
        self.encode_for(extended_version)
    }

    /// Encode a bodyless version-4 request. Saves require `encode_v4_header`
    /// followed by the declared proposal.
    pub fn encode_v4(self) -> [u8; request_bytes] {
        self.encode_for(persistence_version)
    }

    pub fn encode_v4_header(self, body_len: usize) -> Result<[u8; request_bytes], error> {
        self.proposal_header(
            body_len,
            persistence_version,
            maximum_persistence_body_bytes,
        )
    }

    pub fn encode_v5_header(self, body_len: usize) -> Result<[u8; request_bytes], error> {
        self.proposal_header(body_len, baseline_version, maximum_baseline_body_bytes)
    }

    fn proposal_header(
        self,
        body_len: usize,
        protocol: u16,
        maximum: usize,
    ) -> Result<[u8; request_bytes], error> {
        self.validate_body(body_len, maximum)?;
        let mut header = self.encode_for(protocol);
        header[10..12].copy_from_slice(&((request_bytes + body_len) as u16).to_le_bytes());
        Ok(header)
    }

    fn encode_for(self, selected_version: u16) -> [u8; request_bytes] {
        let mut bytes = [0; request_bytes];
        put_header(&mut bytes, request_magic, selected_version);
        bytes[12..16].copy_from_slice(&self.method.to_le_bytes());
        bytes[16..24].copy_from_slice(&self.id.to_le_bytes());
        bytes
    }

    pub const fn id(self) -> u64 {
        self.id
    }

    /// Unknown nonzero methods have canonical frames and can receive a
    /// correlated unsupported reply without launching the setup service.
    pub const fn method(self) -> u32 {
        self.method
    }
}

#[repr(u16)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum status {
    ok = 0,
    unsupported = 1,
    bad_request = 2,
    service_failure = 3,
    session_opened = 4,
    session_closed = 5,
    stale_request = 6,
    previous_page = 7,
    next_page = 8,
    thread_continued = 9,
}

impl status {
    pub const fn page_change(self) -> bool {
        matches!(
            self,
            Self::previous_page | Self::next_page | Self::thread_continued
        )
    }

    pub const fn publishes(self) -> bool {
        matches!(self, Self::ok) || self.page_change()
    }

    fn decode(value: u16) -> Result<Self, error> {
        match value {
            0 => Ok(Self::ok),
            1 => Ok(Self::unsupported),
            2 => Ok(Self::bad_request),
            3 => Ok(Self::service_failure),
            4 => Ok(Self::session_opened),
            5 => Ok(Self::session_closed),
            6 => Ok(Self::stale_request),
            7 => Ok(Self::previous_page),
            8 => Ok(Self::next_page),
            9 => Ok(Self::thread_continued),
            _ => Err(error::status),
        }
    }
}

/// A decision on a complete frame. The controller supplies effects and
/// publishes the response after it has handled the decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum session_action {
    setup_get {
        id: u64,
    },
    appearance_get {
        id: u64,
    },
    #[cfg(feature = "native_renderer_desktop")]
    desktop_get {
        id: u64,
    },
    #[cfg(feature = "native_renderer_sidebar")]
    sidebar_load {
        id: u64,
    },
    #[cfg(feature = "native_renderer_conversation")]
    conversation_load {
        id: u64,
    },
    #[cfg(feature = "native_renderer_persistence")]
    conversation_save {
        id: u64,
    },
    #[cfg(feature = "native_renderer_baseline")]
    edit_draft {
        id: u64,
    },
    #[cfg(feature = "native_renderer_baseline")]
    compose_message {
        id: u64,
    },
    #[cfg(feature = "native_renderer_baseline")]
    compose_turn {
        id: u64,
    },
    #[cfg(feature = "native_renderer_baseline")]
    assistant_reply {
        id: u64,
    },
    #[cfg(feature = "native_renderer_baseline")]
    compose_stream {
        id: u64,
    },
    #[cfg(feature = "native_renderer_baseline")]
    assistant_stream {
        id: u64,
    },
    #[cfg(feature = "native_renderer_baseline")]
    manage_chat {
        id: u64,
    },
    #[cfg(feature = "native_renderer_baseline")]
    history_chat {
        id: u64,
    },
    #[cfg(feature = "native_renderer_baseline")]
    thread_chat {
        id: u64,
    },
    reply {
        id: u64,
        status: status,
    },
}

/// A bounded serial session. Correlation IDs establish order within this
/// session and carry no launch or service authority.
#[derive(Debug)]
pub struct session {
    last_id: u64,
    remaining: usize,
    #[cfg(feature = "native_renderer_baseline")]
    renewals: usize,
    protocol: u16,
    #[cfg(feature = "native_renderer_desktop")]
    desktop: bool,
    #[cfg(feature = "native_renderer_sidebar")]
    sidebar: bool,
    #[cfg(feature = "native_renderer_conversation")]
    conversation: bool,
}

impl session {
    /// Only an explicit first-frame open opts into a session. The controller
    /// sends the empty `session_opened` reply with the opening ID.
    pub fn open(request: request) -> Option<Self> {
        Self::open_for(request, version)
    }

    /// Enter v2 only after decoding an explicit v2 opening frame.
    pub fn open_v2(request: request) -> Option<Self> {
        Self::open_for(request, wide_version)
    }

    /// Enable the desktop method in a negotiated v2 session selected by a
    /// desktop-capable controller. Ordinary v2 sessions keep the prior methods.
    #[cfg(feature = "native_renderer_desktop")]
    pub fn open_desktop(request: request) -> Option<Self> {
        let mut session = Self::open_v2(request)?;
        session.desktop = true;
        Some(session)
    }

    /// Extend the version-2 method set with a scoped sidebar query.
    #[cfg(feature = "native_renderer_sidebar")]
    pub fn open_sidebar(request: request) -> Option<Self> {
        let mut session = Self::open_desktop(request)?;
        session.sidebar = true;
        Some(session)
    }

    /// Open a four-method session with length-delimited replies.
    #[cfg(feature = "native_renderer_sidebar")]
    pub fn open_v3(request: request) -> Option<Self> {
        let mut session = Self::open_for(request, extended_version)?;
        session.desktop = true;
        session.sidebar = true;
        Some(session)
    }

    /// Enable the conversation query only on the five-method version-3 image.
    #[cfg(feature = "native_renderer_conversation")]
    pub fn open_conversation(request: request) -> Option<Self> {
        let mut session = Self::open_v3(request)?;
        session.conversation = true;
        Some(session)
    }

    /// Negotiate the six methods only on an explicit version-4 open.
    #[cfg(feature = "native_renderer_persistence")]
    pub fn open_persistence(request: request) -> Option<Self> {
        let mut session = Self::open_conversation(request)?;
        session.protocol = persistence_version;
        Some(session)
    }

    #[cfg(feature = "native_renderer_baseline")]
    pub fn open_baseline(request: request) -> Option<Self> {
        let mut session = Self::open_conversation(request)?;
        session.protocol = baseline_version;
        Some(session)
    }

    fn open_for(request: request, protocol: u16) -> Option<Self> {
        (request.method() == open_session).then_some(Self {
            protocol,
            last_id: request.id(),
            remaining: session_frame_limit,
            #[cfg(feature = "native_renderer_baseline")]
            renewals: 0,
            #[cfg(feature = "native_renderer_desktop")]
            desktop: false,
            #[cfg(feature = "native_renderer_sidebar")]
            sidebar: false,
            #[cfg(feature = "native_renderer_conversation")]
            conversation: false,
        })
    }

    pub const fn is_v2(&self) -> bool {
        self.protocol == wide_version
    }

    pub const fn is_v3(&self) -> bool {
        self.protocol == extended_version
    }

    pub const fn is_v4(&self) -> bool {
        self.protocol == persistence_version
    }

    pub const fn is_v5(&self) -> bool {
        self.protocol == baseline_version
    }

    pub const fn is_closed(&self) -> bool {
        self.remaining == 0
    }

    pub const fn remaining(&self) -> usize {
        self.remaining
    }

    /// Classify one complete frame. The eighth frame still receives its
    /// reply. Once closed or exhausted, further frames have no action.
    pub fn accept(&mut self, bytes: &[u8]) -> Option<session_action> {
        self.remaining = self.remaining.checked_sub(1)?;
        let Ok(request) = request::decode_for(bytes, self.protocol) else {
            return Some(session_action::reply {
                id: 0,
                status: status::bad_request,
            });
        };
        let id = request.id();
        if id <= self.last_id {
            return Some(session_action::reply {
                id,
                status: status::stale_request,
            });
        }
        self.last_id = id;
        Some(match request.method() {
            setup_get => session_action::setup_get { id },
            appearance_get if self.is_v2() || self.is_v3() || self.is_v4() || self.is_v5() => {
                session_action::appearance_get { id }
            }
            #[cfg(feature = "native_renderer_desktop")]
            desktop_get if self.desktop => session_action::desktop_get { id },
            #[cfg(feature = "native_renderer_sidebar")]
            sidebar_load if self.sidebar => session_action::sidebar_load { id },
            #[cfg(feature = "native_renderer_conversation")]
            conversation_load if self.conversation => session_action::conversation_load { id },
            #[cfg(feature = "native_renderer_persistence")]
            conversation_save if self.is_v4() || self.is_v5() => {
                session_action::conversation_save { id }
            }
            #[cfg(feature = "native_renderer_baseline")]
            edit_draft if self.is_v5() => session_action::edit_draft { id },
            #[cfg(feature = "native_renderer_baseline")]
            compose_message if self.is_v5() => session_action::compose_message { id },
            #[cfg(feature = "native_renderer_baseline")]
            compose_turn if self.is_v5() => session_action::compose_turn { id },
            #[cfg(feature = "native_renderer_baseline")]
            assistant_reply if self.is_v5() => session_action::assistant_reply { id },
            #[cfg(feature = "native_renderer_baseline")]
            compose_stream if self.is_v5() => session_action::compose_stream { id },
            #[cfg(feature = "native_renderer_baseline")]
            assistant_stream if self.is_v5() => session_action::assistant_stream { id },
            #[cfg(feature = "native_renderer_baseline")]
            manage_chat if self.is_v5() => session_action::manage_chat { id },
            #[cfg(feature = "native_renderer_baseline")]
            history_chat if self.is_v5() => session_action::history_chat { id },
            #[cfg(feature = "native_renderer_baseline")]
            thread_chat if self.is_v5() => session_action::thread_chat { id },
            #[cfg(feature = "native_renderer_baseline")]
            renew_session if self.is_v5() && self.renewals < maximum_renewals && id < u64::MAX => {
                // Preserve the ID high-water mark and negotiated methods.
                self.renewals += 1;
                self.remaining = session_frame_limit;
                session_action::reply {
                    id,
                    status: status::session_opened,
                }
            }
            close_session => {
                self.remaining = 0;
                session_action::reply {
                    id,
                    status: status::session_closed,
                }
            }
            _ => session_action::reply {
                id,
                status: status::unsupported,
            },
        })
    }
}

/// The fixed-width reply types pair a body bound with its padded wire size.
pub type reply<'a> = reply_frame<'a, reply_bytes>;
pub type wide_reply<'a> = reply_frame<'a, wide_reply_bytes>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct reply_frame<'a, const width: usize> {
    id: u64,
    status: status,
    body: &'a [u8],
}

impl<'a, const width: usize> reply_frame<'a, width> {
    const fn protocol() -> Result<u16, error> {
        match width {
            reply_bytes => Ok(version),
            wide_reply_bytes => Ok(wide_version),
            _ => Err(error::encoding),
        }
    }

    pub fn try_new(id: u64, status: status, body: &'a [u8]) -> Result<Self, error> {
        Self::protocol()?;
        validate_reply(id, status, body.len(), width - reply_header)?;
        Ok(Self { id, status, body })
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, error> {
        if !valid_header(bytes, reply_magic, width, Self::protocol()?) {
            return Err(error::encoding);
        }
        let status = status::decode(u16::from_le_bytes(bytes[12..14].try_into().unwrap()))?;
        let length = usize::from(u16::from_le_bytes(bytes[14..16].try_into().unwrap()));
        let id = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
        if length > width - reply_header || bytes[reply_header + length..].iter().any(|&b| b != 0) {
            return Err(error::encoding);
        }
        Self::try_new(id, status, &bytes[reply_header..reply_header + length])
    }

    pub fn encode(self) -> [u8; width] {
        let mut bytes = [0; width];
        put_header(
            &mut bytes,
            reply_magic,
            Self::protocol().expect("validated reply width"),
        );
        bytes[12..14].copy_from_slice(&(self.status as u16).to_le_bytes());
        bytes[14..16].copy_from_slice(&(self.body.len() as u16).to_le_bytes());
        bytes[16..24].copy_from_slice(&self.id.to_le_bytes());
        bytes[reply_header..reply_header + self.body.len()].copy_from_slice(self.body);
        bytes
    }

    pub const fn id(self) -> u64 {
        self.id
    }

    pub const fn status(self) -> status {
        self.status
    }

    pub const fn body(self) -> &'a [u8] {
        self.body
    }
}

fn validate_reply(id: u64, status: status, length: usize, limit: usize) -> Result<(), error> {
    if (status == status::bad_request) != (id == 0) {
        return Err(error::identity);
    }
    if status.page_change() && limit != maximum_baseline_body_bytes {
        return Err(error::status);
    }
    if length > limit || status.publishes() == (length == 0) {
        return Err(error::body);
    }
    Ok(())
}

pub type extended_reply<'a> = variable_reply<'a, extended_version>;
pub type baseline_reply<'a> = variable_reply<'a, baseline_version>;
pub type persistence_reply<'a> = variable_reply<'a, persistence_version>;

/// Versions 3 and 4 borrow their complete, unpadded bodies. A transport can
/// send the header and body without a second maximum-sized buffer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct variable_reply<'a, const protocol: u16> {
    id: u64,
    status: status,
    body: &'a [u8],
}

impl<'a, const protocol: u16> variable_reply<'a, protocol> {
    const fn limit() -> Result<usize, error> {
        match protocol {
            extended_version => Ok(maximum_extended_body_bytes),
            persistence_version => Ok(maximum_persistence_body_bytes),
            baseline_version => Ok(maximum_baseline_body_bytes),
            _ => Err(error::encoding),
        }
    }

    pub fn try_new(id: u64, status: status, body: &'a [u8]) -> Result<Self, error> {
        validate_reply(id, status, body.len(), Self::limit()?)?;
        Ok(Self { id, status, body })
    }

    pub fn encode_header(self) -> [u8; extended_reply_header_bytes] {
        let mut bytes = [0; reply_header];
        let length = self.body.len() as u16;
        bytes[..8].copy_from_slice(reply_magic);
        bytes[8..10].copy_from_slice(&protocol.to_le_bytes());
        bytes[10..12].copy_from_slice(&(reply_header as u16 + length).to_le_bytes());
        bytes[12..14].copy_from_slice(&(self.status as u16).to_le_bytes());
        bytes[14..16].copy_from_slice(&length.to_le_bytes());
        bytes[16..24].copy_from_slice(&self.id.to_le_bytes());
        bytes
    }

    fn parse_header(header: &[u8]) -> Result<(usize, status, u64), error> {
        if header.len() != reply_header
            || &header[..8] != reply_magic
            || header[8..10] != protocol.to_le_bytes()
        {
            return Err(error::encoding);
        }
        let width = usize::from(u16::from_le_bytes(header[10..12].try_into().unwrap()));
        let status = status::decode(u16::from_le_bytes(header[12..14].try_into().unwrap()))?;
        let length = usize::from(u16::from_le_bytes(header[14..16].try_into().unwrap()));
        let id = u64::from_le_bytes(header[16..24].try_into().unwrap());
        if width != reply_header + length {
            return Err(error::encoding);
        }
        validate_reply(id, status, length, Self::limit()?)?;
        Ok((width, status, id))
    }

    /// Validate the entire header before reserving space or reading a body.
    pub fn frame_length(header: &[u8]) -> Result<usize, error> {
        Self::parse_header(header).map(|(width, _, _)| width)
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, error> {
        let header = bytes.get(..reply_header).ok_or(error::encoding)?;
        let (width, status, id) = Self::parse_header(header)?;
        if bytes.len() != width {
            return Err(error::encoding);
        }
        Ok(Self {
            id,
            status,
            body: &bytes[reply_header..],
        })
    }

    pub const fn id(self) -> u64 {
        self.id
    }

    pub const fn status(self) -> status {
        self.status
    }

    pub const fn body(self) -> &'a [u8] {
        self.body
    }
}

fn valid_header(bytes: &[u8], magic: &[u8; 8], length: usize, protocol: u16) -> bool {
    bytes.len() == length
        && &bytes[..8] == magic
        && bytes[8..10] == protocol.to_le_bytes()
        && bytes[10..12] == (length as u16).to_le_bytes()
}

fn put_header(bytes: &mut [u8], magic: &[u8; 8], protocol: u16) {
    let length = bytes.len() as u16;
    bytes[..8].copy_from_slice(magic);
    bytes[8..10].copy_from_slice(&protocol.to_le_bytes());
    bytes[10..12].copy_from_slice(&length.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "native_renderer_baseline")]
    #[test]
    fn only_a_fresh_bodyless_v5_request_can_wait_for_the_keyboard() {
        let opening = request::try_new(1, open_session).unwrap();
        for method in [
            edit_draft,
            compose_message,
            compose_turn,
            compose_stream,
            manage_chat,
            history_chat,
            thread_chat,
        ] {
            let edit = request::try_new(2, method).unwrap();
            let mut baseline = session::open_baseline(opening).unwrap();
            let mut legacy = session::open_persistence(opening).unwrap();
            assert_eq!(
                legacy.accept(&edit.encode_v4()),
                Some(session_action::reply {
                    id: 2,
                    status: status::unsupported,
                })
            );
            assert_eq!(edit.encode_v5_header(1), Err(error::body));
            let mut with_body = request::try_new(2, conversation_save)
                .unwrap()
                .encode_v5_header(1)
                .unwrap()
                .to_vec();
            with_body[12..16].copy_from_slice(&method.to_le_bytes());
            with_body.push(b'x');
            assert_eq!(
                baseline.accept(&with_body),
                Some(session_action::reply {
                    id: 0,
                    status: status::bad_request,
                })
            );
            let frame = edit.encode_v5_header(0).unwrap();
            assert_eq!(
                baseline.accept(&frame),
                Some(if method == edit_draft {
                    session_action::edit_draft { id: 2 }
                } else if method == compose_message {
                    session_action::compose_message { id: 2 }
                } else if method == compose_turn {
                    session_action::compose_turn { id: 2 }
                } else if method == compose_stream {
                    session_action::compose_stream { id: 2 }
                } else if method == manage_chat {
                    session_action::manage_chat { id: 2 }
                } else if method == history_chat {
                    session_action::history_chat { id: 2 }
                } else {
                    session_action::thread_chat { id: 2 }
                })
            );
            assert_eq!(
                baseline.accept(&frame),
                Some(session_action::reply {
                    id: 2,
                    status: status::stale_request,
                })
            );
            assert_eq!(baseline.remaining(), session_frame_limit - 3);
        }
    }

    #[test]
    fn only_v5_can_publish_a_nonempty_page_change() {
        for direction in [
            status::previous_page,
            status::next_page,
            status::thread_continued,
        ] {
            assert_eq!(reply::try_new(9, direction, b"x"), Err(error::status));
            assert_eq!(wide_reply::try_new(9, direction, b"x"), Err(error::status));
            assert_eq!(
                extended_reply::try_new(9, direction, b"x"),
                Err(error::status)
            );
            assert_eq!(
                persistence_reply::try_new(9, direction, b"x"),
                Err(error::status)
            );
            assert_eq!(baseline_reply::try_new(9, direction, b""), Err(error::body));
            assert_eq!(
                baseline_reply::try_new(0, direction, b"x"),
                Err(error::identity)
            );
            let original = baseline_reply::try_new(9, direction, b"state").unwrap();
            let mut frame = original.encode_header().to_vec();
            frame.extend_from_slice(original.body());
            assert_eq!(baseline_reply::decode(&frame), Ok(original));
            frame[8] = 4;
            assert_eq!(persistence_reply::decode(&frame), Err(error::status));
        }
    }

    #[cfg(feature = "native_renderer_baseline")]
    #[test]
    fn renewal_is_bodyless_fresh_finite_and_v5_only() {
        let opening = request::try_new(1, open_session).unwrap();
        let renew = request::try_new(9, renew_session).unwrap();
        let mut legacy = session::open_persistence(opening).unwrap();
        let reply = |id, status| Some(session_action::reply { id, status });
        assert_eq!(
            legacy.accept(&renew.encode_v4()),
            reply(9, status::unsupported)
        );
        assert_eq!(legacy.remaining(), session_frame_limit - 1);
        assert_eq!(renew.encode_v5_header(1), Err(error::body));
        let mut malformed = renew.encode_v5_header(0).unwrap().to_vec();
        malformed[10] += 1;
        malformed.push(0);
        let mut live = session::open_baseline(opening).unwrap();
        for _ in 1..session_frame_limit {
            assert_eq!(live.accept(&malformed), reply(0, status::bad_request));
        }
        let frame = renew.encode_v5_header(0).unwrap();
        assert_eq!(live.remaining(), 1);
        assert_eq!(live.accept(&frame), reply(9, status::session_opened));
        assert_eq!(live.remaining(), session_frame_limit);
        assert_eq!(live.accept(&frame), reply(9, status::stale_request));
        let replay = request::try_new(8, manage_chat)
            .unwrap()
            .encode_v5_header(0)
            .unwrap();
        assert_eq!(live.accept(&replay), reply(8, status::stale_request));
        assert_eq!(live.remaining(), session_frame_limit - 2);
        let renewal = |id| {
            request::try_new(id, renew_session)
                .unwrap()
                .encode_v5_header(0)
                .unwrap()
        };
        for id in 10..9 + maximum_renewals as u64 {
            assert_eq!(live.accept(&renewal(id)), reply(id, status::session_opened));
        }
        let id = 9 + maximum_renewals as u64;
        assert_eq!(live.accept(&renewal(id)), reply(id, status::unsupported));
        assert_eq!(live.remaining(), session_frame_limit - 1);
        let close = request::try_new(id + 1, close_session)
            .unwrap()
            .encode_v5_header(0)
            .unwrap();
        assert_eq!(live.accept(&close), reply(id + 1, status::session_closed));
        assert_eq!(live.accept(&renewal(id + 2)), None);
        let mut exhausted = session::open_baseline(opening).unwrap();
        assert_eq!(
            exhausted.accept(&renewal(u64::MAX)),
            reply(u64::MAX, status::unsupported)
        );
        for _ in 1..session_frame_limit {
            assert_eq!(exhausted.accept(&frame), reply(9, status::stale_request));
        }
        assert_eq!(exhausted.accept(&frame), None);
    }

    #[cfg(feature = "native_renderer_baseline")]
    #[test]
    fn assistant_text_is_bounded_and_exclusive_to_v5() {
        let request = request::try_new(2, assistant_reply).unwrap();
        assert_eq!(request.encode_v4_header(1), Err(error::body));
        assert_eq!(
            request.encode_v5_header(maximum_assistant_bytes + 1),
            Err(error::body)
        );
        for length in [0, 1, maximum_assistant_bytes] {
            let mut packet = request.encode_v5_header(length).unwrap().to_vec();
            packet.resize(request_bytes + length, b'x');
            let mut baseline =
                session::open_baseline(request::try_new(1, open_session).unwrap()).unwrap();
            assert_eq!(
                baseline.accept(&packet),
                Some(session_action::assistant_reply { id: 2 })
            );
            assert_eq!(
                baseline.accept(&packet),
                Some(session_action::reply {
                    id: 2,
                    status: status::stale_request
                })
            );
        }
    }

    #[test]
    fn baseline_packets_are_bounded_and_distinct_from_version_four() {
        let opening = request::try_new(1, open_session).unwrap();
        let header = opening.encode_v5_header(0).unwrap();
        assert_eq!(request::decode_v5(&header), Ok(opening));
        assert!(request::decode_v4(&header).is_err());
        assert!(request::decode_v5(&opening.encode_v4()).is_err());
        let save = request::try_new(2, conversation_save).unwrap();
        assert_eq!(save.encode_v5_header(0), Err(error::body));
        assert_eq!(
            save.encode_v5_header(maximum_baseline_body_bytes + 1),
            Err(error::body)
        );
        assert_eq!(opening.encode_v5_header(1), Err(error::body));
        let header = save.encode_v5_header(maximum_baseline_body_bytes).unwrap();
        let mut packet = [b'x'; request_bytes + maximum_baseline_body_bytes];
        packet[..request_bytes].copy_from_slice(&header);
        assert_eq!(request::frame_length_v5(&header), Ok(packet.len()));
        assert!(request::frame_length_v4(&header).is_err());
        assert_eq!(request::decode_v5(&packet), Ok(save));
        assert!(request::decode_v5(&packet[0..packet.len() - 1]).is_err());
        let header = baseline_reply::try_new(2, status::ok, &packet[request_bytes..])
            .unwrap()
            .encode_header();
        packet[..request_bytes].copy_from_slice(&header);
        assert_eq!(
            baseline_reply::decode(&packet).unwrap().body().len(),
            maximum_baseline_body_bytes
        );
        assert!(persistence_reply::decode(&packet).is_err());
        assert!(baseline_reply::try_new(2, status::service_failure, b"partial").is_err());
    }

    #[test]
    fn sessions_bind_the_version_before_dispatch_and_ordering() {
        let opening = request::try_new(12, open_session).unwrap();
        let encoded = opening.encode_v2();
        assert_eq!(&encoded[..12], b"ANMRQ001\x02\x00\x18\x00");
        assert!(request::decode(&encoded).is_err());
        assert!(request::decode_v2(&opening.encode()).is_err());
        let mut wide = session::open_v2(request::decode_v2(&encoded).unwrap()).unwrap();
        let mut legacy = session::open(opening).unwrap();
        let get = request::try_new(13, appearance_get).unwrap();
        assert_eq!(
            legacy.accept(&get.encode()),
            Some(session_action::reply {
                id: 13,
                status: status::unsupported
            })
        );
        assert_eq!(
            wide.accept(&get.encode()),
            Some(session_action::reply {
                id: 0,
                status: status::bad_request
            })
        );
        assert_eq!(
            wide.accept(&get.encode_v2()),
            Some(session_action::appearance_get { id: 13 })
        );
        let setup = request::try_new(14, setup_get).unwrap();
        assert_eq!(
            wide.accept(&setup.encode_v2()),
            Some(session_action::setup_get { id: 14 })
        );
        assert_eq!(
            wide.accept(&get.encode_v2()),
            Some(session_action::reply {
                id: 13,
                status: status::stale_request
            })
        );
    }

    #[cfg(feature = "native_renderer_desktop")]
    #[test]
    fn desktop_dispatch_requires_the_selected_wide_session() {
        let opening = request::try_new(50, open_session).unwrap();
        let desktop = request::try_new(51, desktop_get).unwrap();
        assert!(session::open_desktop(desktop).is_none());
        let mut legacy = session::open(opening).unwrap();
        let mut wide = session::open_v2(opening).unwrap();
        assert_eq!(
            legacy.accept(&desktop.encode()),
            Some(session_action::reply {
                id: 51,
                status: status::unsupported
            })
        );
        assert_eq!(
            wide.accept(&desktop.encode_v2()),
            Some(session_action::reply {
                id: 51,
                status: status::unsupported
            })
        );
        let mut selected = session::open_desktop(opening).unwrap();
        assert_eq!(
            selected.accept(&desktop.encode()),
            Some(session_action::reply {
                id: 0,
                status: status::bad_request
            })
        );
        assert_eq!(
            selected.accept(&desktop.encode_v2()),
            Some(session_action::desktop_get { id: 51 })
        );
        assert_eq!(
            selected.accept(&desktop.encode_v2()),
            Some(session_action::reply {
                id: 51,
                status: status::stale_request
            })
        );
        assert_eq!(
            selected.accept(&request::try_new(52, setup_get).unwrap().encode_v2()),
            Some(session_action::setup_get { id: 52 })
        );
        assert_eq!(
            selected.accept(&request::try_new(53, appearance_get).unwrap().encode_v2()),
            Some(session_action::appearance_get { id: 53 })
        );
    }

    #[test]
    fn sidebar_requires_an_explicit_four_method_session() {
        let opening = request::try_new(50, open_session).unwrap();
        let query = request::try_new(51, sidebar_load).unwrap();
        for mut session in [
            session::open(opening).unwrap(),
            session::open_v2(opening).unwrap(),
            #[cfg(feature = "native_renderer_desktop")]
            session::open_desktop(opening).unwrap(),
        ] {
            let frame = if session.is_v2() {
                query.encode_v2()
            } else {
                query.encode()
            };
            assert_eq!(
                session.accept(&frame),
                Some(session_action::reply {
                    id: 51,
                    status: status::unsupported
                })
            );
        }
    }

    #[cfg(feature = "native_renderer_sidebar")]
    #[test]
    fn sidebar_shares_the_wide_session_order_and_frame_budget() {
        let query = request::try_new(2, sidebar_load).unwrap();
        assert!(session::open_sidebar(query).is_none());
        let mut session =
            session::open_sidebar(request::try_new(1, open_session).unwrap()).unwrap();
        assert_eq!(
            session.accept(&query.encode()),
            Some(session_action::reply {
                id: 0,
                status: status::bad_request
            })
        );
        assert_eq!(
            session.accept(&query.encode_v2()),
            Some(session_action::sidebar_load { id: 2 })
        );
        assert_eq!(
            session.accept(&query.encode_v2()),
            Some(session_action::reply {
                id: 2,
                status: status::stale_request
            })
        );
        for (id, method, action) in [
            (3, desktop_get, session_action::desktop_get { id: 3 }),
            (4, setup_get, session_action::setup_get { id: 4 }),
            (5, appearance_get, session_action::appearance_get { id: 5 }),
            (6, sidebar_load, session_action::sidebar_load { id: 6 }),
            (7, sidebar_load, session_action::sidebar_load { id: 7 }),
        ] {
            let frame = request::try_new(id, method).unwrap().encode_v2();
            assert_eq!(session.accept(&frame), Some(action));
        }
        assert!(session.is_closed());
        assert_eq!(session.accept(&query.encode_v2()), None);
    }

    #[cfg(feature = "native_renderer_sidebar")]
    #[test]
    fn extended_sessions_require_an_open_and_keep_one_order_and_budget() {
        let first = request::try_new(10, open_session).unwrap().encode_v3();
        assert_eq!(&first[..12], b"ANMRQ001\x03\x00\x18\x00");
        assert!(request::decode_v2(&first).is_err());
        assert!(request::decode(&first).is_err());
        assert!(session::open_v3(request::try_new(10, sidebar_load).unwrap()).is_none());
        let mut session = session::open_v3(request::decode_v3(&first).unwrap()).unwrap();
        assert!(session.is_v3() && !session.is_v2());
        let stale = request::try_new(12, sidebar_load).unwrap();
        for wrong in [stale.encode(), stale.encode_v2()] {
            assert_eq!(
                session.accept(&wrong),
                Some(session_action::reply {
                    id: 0,
                    status: status::bad_request
                })
            );
        }
        for (id, method, action) in [
            (11, desktop_get, session_action::desktop_get { id: 11 }),
            (12, sidebar_load, session_action::sidebar_load { id: 12 }),
            (
                13,
                appearance_get,
                session_action::appearance_get { id: 13 },
            ),
            (14, setup_get, session_action::setup_get { id: 14 }),
        ] {
            let frame = request::try_new(id, method).unwrap().encode_v3();
            assert_eq!(session.accept(&frame), Some(action));
        }
        assert_eq!(
            session.accept(&stale.encode_v3()),
            Some(session_action::reply {
                id: 12,
                status: status::stale_request
            })
        );
        assert_eq!(session.remaining(), 1);
        let last = request::try_new(15, desktop_get).unwrap().encode_v3();
        assert_eq!(
            session.accept(&last),
            Some(session_action::desktop_get { id: 15 })
        );
        assert!(session.is_closed());
        assert_eq!(session.accept(&last), None);
    }

    #[test]
    fn earlier_sessions_cannot_dispatch_conversations() {
        let open = request::try_new(1, open_session).unwrap();
        let query = request::try_new(2, conversation_load).unwrap();
        for mut session in [
            session::open(open).unwrap(),
            session::open_v2(open).unwrap(),
            #[cfg(feature = "native_renderer_desktop")]
            session::open_desktop(open).unwrap(),
            #[cfg(feature = "native_renderer_sidebar")]
            session::open_sidebar(open).unwrap(),
            #[cfg(feature = "native_renderer_sidebar")]
            session::open_v3(open).unwrap(),
        ] {
            let frame = if session.is_v3() {
                query.encode_v3()
            } else if session.is_v2() {
                query.encode_v2()
            } else {
                query.encode()
            };
            assert_eq!(
                session.accept(&frame),
                Some(session_action::reply {
                    id: 2,
                    status: status::unsupported,
                })
            );
        }
    }

    #[cfg(feature = "native_renderer_conversation")]
    #[test]
    fn conversation_shares_the_version_three_session_order_and_frame_budget() {
        let query = request::try_new(2, conversation_load).unwrap();
        assert!(session::open_conversation(query).is_none());
        let mut session =
            session::open_conversation(request::try_new(1, open_session).unwrap()).unwrap();
        assert!(session.is_v3());
        assert_eq!(
            session.accept(&query.encode_v2()),
            Some(session_action::reply {
                id: 0,
                status: status::bad_request,
            })
        );
        assert_eq!(
            session.accept(&query.encode_v3()),
            Some(session_action::conversation_load { id: 2 })
        );
        assert_eq!(
            session.accept(&query.encode_v3()),
            Some(session_action::reply {
                id: 2,
                status: status::stale_request,
            })
        );
        for (id, method, action) in [
            (3, sidebar_load, session_action::sidebar_load { id: 3 }),
            (4, desktop_get, session_action::desktop_get { id: 4 }),
            (5, setup_get, session_action::setup_get { id: 5 }),
            (6, appearance_get, session_action::appearance_get { id: 6 }),
            (
                7,
                conversation_load,
                session_action::conversation_load { id: 7 },
            ),
        ] {
            assert_eq!(
                session.accept(&request::try_new(id, method).unwrap().encode_v3()),
                Some(action)
            );
        }
        assert!(session.is_closed());
        assert_eq!(
            session.accept(&request::try_new(8, conversation_load).unwrap().encode_v3()),
            None
        );
    }

    #[test]
    fn version_four_requires_exactly_one_nonempty_save_proposal() {
        let save = request::try_new(8, conversation_save).unwrap();
        let mut frame = [0; request_bytes + maximum_persistence_body_bytes + 1];
        let width = frame.len() - 1;
        let header = save
            .encode_v4_header(maximum_persistence_body_bytes)
            .unwrap();
        assert_eq!(&header[..16], b"ANMRQ001\x04\x00\x18\x0c\x06\x00\x00\x00");
        assert_eq!(request::frame_length_v4(&header), Ok(width));
        frame[..request_bytes].copy_from_slice(&header);
        assert_eq!(request::decode_v4(&frame[..width]), Ok(save));
        assert!(request::decode_v4(&frame).is_err());
        for end in 0..width {
            assert!(request::decode_v4(&frame[..end]).is_err());
        }
        for length in [0, maximum_persistence_body_bytes + 1, usize::MAX] {
            assert_eq!(save.encode_v4_header(length), Err(error::body));
        }
        for length in [0, 23, 3097, u16::MAX] {
            frame[10..12].copy_from_slice(&length.to_le_bytes());
            assert!(request::frame_length_v4(&frame[..request_bytes]).is_err());
        }
        frame[..request_bytes].copy_from_slice(&header);
        for method in [
            setup_get,
            conversation_load,
            open_session,
            close_session,
            999,
        ] {
            let other = request::try_new(8, method).unwrap();
            assert_eq!(request::decode_v4(&other.encode_v4()), Ok(other));
            assert_eq!(other.encode_v4_header(1), Err(error::body));
            frame[12..16].copy_from_slice(&method.to_le_bytes());
            assert_eq!(request::decode_v4(&frame[..width]), Err(error::body));
        }
    }

    #[cfg(feature = "native_renderer_persistence")]
    #[test]
    fn saves_share_the_version_four_id_and_frame_budget() {
        let open = request::try_new(1, open_session).unwrap();
        let save = request::try_new(2, conversation_save).unwrap();
        let mut previous = session::open_conversation(open).unwrap();
        assert_eq!(
            previous.accept(&save.encode_v3()),
            Some(session_action::reply {
                id: 2,
                status: status::unsupported
            })
        );
        let mut active = session::open_persistence(open).unwrap();
        assert!(active.is_v4());
        assert!(session::open_persistence(save).is_none());
        for bad in [save.encode_v3(), save.encode_v4()] {
            assert_eq!(request::frame_length_v4(&bad), Ok(request_bytes));
            assert_eq!(
                active.accept(&bad),
                Some(session_action::reply {
                    id: 0,
                    status: status::bad_request
                })
            );
        }
        let mut frame = [0; request_bytes + 1];
        frame[..request_bytes].copy_from_slice(&save.encode_v4_header(1).unwrap());
        assert_eq!(
            active.accept(&frame),
            Some(session_action::conversation_save { id: 2 })
        );
        assert_eq!(
            active.accept(&frame),
            Some(session_action::reply {
                id: 2,
                status: status::stale_request
            })
        );
        for (id, method, action) in [
            (
                3,
                conversation_load,
                session_action::conversation_load { id: 3 },
            ),
            (4, appearance_get, session_action::appearance_get { id: 4 }),
            (5, desktop_get, session_action::desktop_get { id: 5 }),
            (6, sidebar_load, session_action::sidebar_load { id: 6 }),
        ] {
            assert_eq!(
                active.accept(&request::try_new(id, method).unwrap().encode_v4()),
                Some(action)
            );
        }
        assert!(active.is_closed());
        assert_eq!(active.accept(&frame), None);
    }

    #[test]
    fn version_four_replies_keep_their_own_width_and_version() {
        let mut frame = [b'x'; reply_header + maximum_persistence_body_bytes + 1];
        let bytes = frame.len() - 1;
        let header = persistence_reply::try_new(8, status::ok, &frame[reply_header..bytes])
            .unwrap()
            .encode_header();
        frame[..reply_header].copy_from_slice(&header);
        assert_eq!(&header[..16], b"ANMRS001\x04\x00\x18\x0c\x00\x00\x00\x0c");
        assert_eq!(persistence_reply::frame_length(&header), Ok(bytes));
        assert_eq!(
            persistence_reply::decode(&frame[..bytes]).unwrap().body(),
            &frame[reply_header..bytes]
        );
        assert!(persistence_reply::decode(&frame).is_err());
        assert!(persistence_reply::decode(&frame[..bytes - 1]).is_err());
        assert!(persistence_reply::try_new(8, status::ok, &frame[reply_header..]).is_err());
        assert!(extended_reply::frame_length(&header).is_err());
        frame[8] = 3;
        assert!(extended_reply::decode(&frame[..bytes]).is_err());
        assert!(persistence_reply::decode(&frame[..bytes]).is_err());
        assert!(persistence_reply::try_new(8, status::service_failure, b"x").is_err());
        assert_eq!(
            persistence_reply::try_new(8, status::service_failure, b"")
                .unwrap()
                .encode_header()[10],
            24
        );
    }

    #[test]
    fn extended_replies_have_exact_width_and_no_padding() {
        let mut bytes = [0; reply_header + maximum_extended_body_bytes + 1];
        let body = [b'x'; maximum_extended_body_bytes + 1];
        for n in [1, 256, 512, 513, maximum_extended_body_bytes] {
            let response = extended_reply::try_new(19, status::ok, &body[..n]).unwrap();
            let header = response.encode_header();
            assert_eq!(&header[..10], b"ANMRS001\x03\x00");
            assert_eq!(&header[10..12], &((reply_header + n) as u16).to_le_bytes());
            assert_eq!(&header[14..16], &(n as u16).to_le_bytes());
            assert_eq!(&header[16..], &19_u64.to_le_bytes());
            let size = extended_reply::frame_length(&header).unwrap();
            let (prefix, payload) = bytes.split_at_mut(reply_header);
            prefix.copy_from_slice(&header);
            payload[..n].copy_from_slice(response.body());
            assert_eq!(extended_reply::decode(&bytes[..size]), Ok(response));
            assert_eq!(
                extended_reply::decode(&bytes[..size - 1]),
                Err(error::encoding)
            );
            assert_eq!(
                extended_reply::decode(&bytes[..size + 1]),
                Err(error::encoding)
            );
            assert!(reply::decode(&bytes[..size]).is_err());
            assert!(wide_reply::decode(&bytes[..size]).is_err());
        }
        assert_eq!(
            extended_reply::try_new(19, status::ok, &body),
            Err(error::body)
        );
        for outcome in [
            status::unsupported,
            status::bad_request,
            status::service_failure,
            status::session_opened,
            status::session_closed,
            status::stale_request,
        ] {
            let id = if outcome == status::bad_request {
                0
            } else {
                12
            };
            let response = extended_reply::try_new(id, outcome, &[]).unwrap();
            assert_eq!(
                extended_reply::decode(&response.encode_header()),
                Ok(response)
            );
            assert_eq!(extended_reply::try_new(id, outcome, b"x"), Err(error::body));
        }
    }

    #[test]
    fn extended_headers_are_checked_before_reading_the_body() {
        let header = extended_reply::try_new(1, status::ok, b"x")
            .unwrap()
            .encode_header();
        for n in 0..reply_header {
            assert_eq!(
                extended_reply::frame_length(&header[..n]),
                Err(error::encoding)
            );
            assert_eq!(extended_reply::decode(&header[..n]), Err(error::encoding));
        }
        for (offset, value, reason) in [
            (0, 0, error::encoding),
            (8, 2, error::encoding),
            (10, 24, error::encoding),
            (12, 255, error::status),
            (12, status::service_failure as u8, error::body),
            (14, 0, error::encoding),
            (16, 0, error::identity),
        ] {
            let mut invalid = header;
            invalid[offset] = value;
            assert_eq!(extended_reply::frame_length(&invalid), Err(reason));
        }
        for n in [0, 2049, 65000] {
            let mut invalid = header;
            invalid[10..12].copy_from_slice(&(reply_header as u16 + n).to_le_bytes());
            invalid[14..16].copy_from_slice(&n.to_le_bytes());
            assert_eq!(extended_reply::frame_length(&invalid), Err(error::body));
        }
        let mut failure = extended_reply::try_new(0, status::bad_request, &[])
            .unwrap()
            .encode_header();
        failure[16] = 1;
        assert_eq!(extended_reply::frame_length(&failure), Err(error::identity));
    }

    #[test]
    fn wide_replies_preserve_the_bound_and_refuse_cross_version_decoding() {
        let body = [b'x'; maximum_wide_body_bytes];
        let full = wide_reply::try_new(19, status::ok, &body).unwrap();
        let encoded = full.encode();
        assert_eq!(&encoded[..16], b"ANMRS001\x02\x00\x18\x02\x00\x00\x00\x02");
        assert_eq!(wide_reply::decode(&encoded), Ok(full));
        assert_eq!(reply::decode(&encoded), Err(error::encoding));
        assert_eq!(reply::try_new(19, status::ok, &body), Err(error::body));
        assert_eq!(
            wide_reply::try_new(19, status::ok, &[0; 513]),
            Err(error::body)
        );
        let mut malformed = wide_reply::try_new(19, status::ok, &body[..318])
            .unwrap()
            .encode();
        malformed[535] = 1;
        assert_eq!(wide_reply::decode(&malformed), Err(error::encoding));
        malformed[535] = 0;
        malformed[8] = 1;
        assert_eq!(wide_reply::decode(&malformed), Err(error::encoding));
        let legacy = reply::try_new(20, status::session_opened, &[]).unwrap();
        assert_eq!(wide_reply::decode(&legacy.encode()), Err(error::encoding));
    }

    fn frame(id: u64, method: u32) -> [u8; request_bytes] {
        request::try_new(id, method).unwrap().encode()
    }

    #[test]
    fn session_orders_ids_before_dispatch_and_closes_only_on_fresh_close() {
        for method in [setup_get, close_session, 2] {
            assert!(session::open(request::try_new(10, method).unwrap()).is_none());
        }
        let mut session = session::open(request::try_new(10, open_session).unwrap()).unwrap();
        assert_eq!(session.remaining(), session_frame_limit);
        assert_eq!(
            session.accept(&frame(10, close_session)),
            Some(session_action::reply {
                id: 10,
                status: status::stale_request
            })
        );
        assert!(!session.is_closed());

        let mut malformed = frame(u64::MAX, setup_get);
        malformed[0] ^= 1;
        assert_eq!(
            session.accept(&malformed),
            Some(session_action::reply {
                id: 0,
                status: status::bad_request
            })
        );
        assert_eq!(
            session.accept(&frame(11, open_session)),
            Some(session_action::reply {
                id: 11,
                status: status::unsupported
            })
        );
        assert_eq!(
            session.accept(&frame(11, setup_get)),
            Some(session_action::reply {
                id: 11,
                status: status::stale_request
            })
        );
        assert_eq!(
            session.accept(&frame(12, setup_get)),
            Some(session_action::setup_get { id: 12 })
        );
        assert_eq!(session.remaining(), 3);
        assert_eq!(
            session.accept(&frame(u64::MAX, close_session)),
            Some(session_action::reply {
                id: u64::MAX,
                status: status::session_closed
            })
        );
        assert!(session.is_closed());
        assert_eq!(session.accept(&frame(13, setup_get)), None);
    }

    #[test]
    fn all_frames_count_and_the_final_one_has_a_reply() {
        let mut session = session::open(request::try_new(1, open_session).unwrap()).unwrap();
        let invalid = [0; request_bytes];
        for used in 1..session_frame_limit {
            assert_eq!(
                session.accept(&invalid),
                Some(session_action::reply {
                    id: 0,
                    status: status::bad_request
                })
            );
            assert_eq!(session.remaining(), session_frame_limit - used);
            assert!(!session.is_closed());
        }
        assert_eq!(
            session.accept(&frame(2, setup_get)),
            Some(session_action::setup_get { id: 2 })
        );
        assert!(session.is_closed());
        assert_eq!(session.remaining(), 0);
        assert_eq!(session.accept(&frame(3, setup_get)), None);
    }

    #[test]
    fn session_statuses_carry_only_a_nonzero_correlation_id() {
        for (value, status) in [
            (4u16, status::session_opened),
            (5, status::session_closed),
            (6, status::stale_request),
        ] {
            let expected = reply::try_new(7, status, b"").unwrap();
            let wire = expected.encode();
            assert_eq!(&wire[..12], b"ANMRS001\x01\x00\x18\x01");
            assert_eq!(&wire[12..16], &[value as u8, 0, 0, 0]);
            assert_eq!(reply::decode(&wire), Ok(expected));
            assert_eq!(reply::try_new(0, status, b""), Err(error::identity));
            assert_eq!(reply::try_new(7, status, b"unexpected"), Err(error::body));
        }
    }

    #[test]
    fn request_requires_one_fixed_frame_and_preserves_unknown_method() {
        let valid = request::try_new(0x1234, setup_get).unwrap();
        assert_eq!(
            valid.encode(),
            *b"ANMRQ001\x01\x00\x18\x00\x01\x00\x00\x00\x34\x12\x00\x00\x00\x00\x00\x00"
        );
        assert_eq!(request::decode(&valid.encode()), Ok(valid));
        let unknown = request::try_new(7, 2).unwrap();
        assert_eq!(request::decode(&unknown.encode()), Ok(unknown));
        assert_eq!(request::try_new(0, setup_get), Err(error::identity));
        assert_eq!(request::try_new(1, 0), Err(error::method));
        assert_eq!(request::decode(&valid.encode()[..23]), Err(error::encoding));
        for position in 0..12 {
            let mut malformed = valid.encode();
            malformed[position] ^= 0x80;
            assert_eq!(request::decode(&malformed), Err(error::encoding));
        }
    }

    #[test]
    fn reply_preserves_exact_body_and_rejects_ambiguous_negative_results() {
        let body = [0x60; maximum_body_bytes];
        let valid = reply::try_new(17, status::ok, &body).unwrap();
        let encoded = valid.encode();
        assert_eq!(&encoded[..16], b"ANMRS001\x01\x00\x18\x01\x00\x00\x00\x01");
        assert_eq!(reply::decode(&encoded), Ok(valid));
        let unsupported = reply::try_new(17, status::unsupported, b"").unwrap();
        let mut encoded = unsupported.encode();
        assert_eq!(reply::decode(&encoded), Ok(unsupported));
        assert_eq!(
            reply::try_new(0, status::service_failure, b""),
            Err(error::identity)
        );
        assert_eq!(
            reply::try_new(17, status::bad_request, b""),
            Err(error::identity)
        );
        assert_eq!(
            reply::try_new(17, status::unsupported, b"x"),
            Err(error::body)
        );
        assert_eq!(reply::try_new(17, status::ok, b""), Err(error::body));
        let malformed = reply::try_new(0, status::bad_request, b"").unwrap();
        assert_eq!(reply::decode(&malformed.encode()), Ok(malformed));
        encoded[reply_header] = 1;
        assert_eq!(reply::decode(&encoded), Err(error::encoding));
        encoded[12] = 10;
        assert_eq!(reply::decode(&encoded), Err(error::status));
    }
}
