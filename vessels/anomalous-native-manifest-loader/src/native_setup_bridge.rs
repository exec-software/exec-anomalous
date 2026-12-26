//! Bind scoped inputs to admitted renderer queries and stage one complete reply.

use super::call;
use anomalous_document_protocol::durable::{
    io_error, sector_io, sector_size,
    setup::{recover, setup_identity},
};
#[cfg(not(feature = "native_renderer_preferences"))]
use anomalous_native_runtime::execution_report::output_budget;
use anomalous_native_runtime::{
    program_renderer_reply_write_operation, program_setup_sector_read_operation, program_status,
    service, setup_state_grant, setup_state_read_bytes, validate_renderer_text,
};
use anomalous_program_executor::{
    console_request, console_sink, error,
    flow::{setup_state_provider, setup_state_request},
    service_error,
};

#[cfg(feature = "native_renderer_preferences")]
use anomalous_native_runtime::{
    appearance_bridge_launch, appearance_state_grant, appearance_state_read_bytes,
    program_appearance_state_read_operation, program_descriptor, setup_bridge_launch,
};
#[cfg(feature = "native_renderer_conversation")]
use anomalous_native_runtime::{
    conversation_bridge_launch, conversation_state_grant, conversation_state_read_bytes,
    program_conversation_state_read_operation,
};
#[cfg(feature = "native_renderer_persistence")]
use anomalous_native_runtime::{
    conversation_update_grant, conversation_update_launch, program_conversation_update_operation,
};
#[cfg(feature = "native_renderer_desktop")]
use anomalous_native_runtime::{
    desktop_bridge_launch, desktop_state_grant, desktop_state_read_bytes,
    program_desktop_state_read_operation,
};
#[cfg(feature = "native_renderer_sidebar")]
use anomalous_native_runtime::{
    program_sidebar_state_read_operation, sidebar_bridge_launch, sidebar_state_grant,
    sidebar_state_read_bytes,
};
#[cfg(feature = "native_renderer_preferences")]
use anomalous_program_executor::flow::{preference_state_provider, preference_state_request};
#[cfg(feature = "native_renderer_preferences")]
use anomalous_program_flow::preference_response::preference_kind;

#[cfg(feature = "native_renderer_preferences")]
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum route {
    setup,
    appearance,
    #[cfg(feature = "native_renderer_desktop")]
    desktop,
    #[cfg(feature = "native_renderer_sidebar")]
    sidebar,
    #[cfg(feature = "native_renderer_conversation")]
    conversation,
    #[cfg(feature = "native_renderer_baseline")]
    save,
}

#[cfg(feature = "native_renderer_preferences")]
pub(super) enum launch {
    setup(setup_bridge_launch),
    appearance(appearance_bridge_launch),
    #[cfg(feature = "native_renderer_desktop")]
    desktop(desktop_bridge_launch),
    #[cfg(feature = "native_renderer_sidebar")]
    sidebar(sidebar_bridge_launch),
    #[cfg(feature = "native_renderer_conversation")]
    conversation(conversation_bridge_launch),
    #[cfg(feature = "native_renderer_persistence")]
    update(conversation_update_launch),
}

#[cfg(feature = "native_renderer_preferences")]
impl launch {
    pub(super) fn decode(bytes: &[u8]) -> Self {
        #[cfg(feature = "native_renderer_desktop")]
        if let Ok(desktop) = desktop_bridge_launch::decode(bytes) {
            return Self::desktop(desktop);
        }
        #[cfg(feature = "native_renderer_sidebar")]
        if let Ok(sidebar) = sidebar_bridge_launch::decode(bytes) {
            return Self::sidebar(sidebar);
        }
        #[cfg(feature = "native_renderer_conversation")]
        if let Ok(conversation) = conversation_bridge_launch::decode(bytes) {
            return Self::conversation(conversation);
        }
        #[cfg(feature = "native_renderer_persistence")]
        if let Ok(update) = conversation_update_launch::decode(bytes) {
            return Self::update(update);
        }
        if let Ok(appearance) = appearance_bridge_launch::decode(bytes) {
            Self::appearance(appearance)
        } else {
            Self::setup(setup_bridge_launch::decode(bytes).unwrap())
        }
    }

    pub(super) fn route(&self) -> route {
        match self {
            Self::setup(_) => route::setup,
            Self::appearance(_) => route::appearance,
            #[cfg(feature = "native_renderer_desktop")]
            Self::desktop(_) => route::desktop,
            #[cfg(feature = "native_renderer_sidebar")]
            Self::sidebar(_) => route::sidebar,
            #[cfg(feature = "native_renderer_conversation")]
            Self::conversation(_) => route::conversation,
            #[cfg(feature = "native_renderer_persistence")]
            Self::update(_) => {
                #[cfg(feature = "native_renderer_baseline")]
                {
                    route::save
                }
                #[cfg(not(feature = "native_renderer_baseline"))]
                {
                    route::conversation
                }
            }
        }
    }

    pub(super) fn program(&self) -> &program_descriptor {
        match self {
            Self::setup(launch) => launch.program(),
            Self::appearance(launch) => launch.program(),
            #[cfg(feature = "native_renderer_desktop")]
            Self::desktop(launch) => launch.program(),
            #[cfg(feature = "native_renderer_sidebar")]
            Self::sidebar(launch) => launch.program(),
            #[cfg(feature = "native_renderer_conversation")]
            Self::conversation(launch) => launch.program(),
            #[cfg(feature = "native_renderer_persistence")]
            Self::update(launch) => launch.program(),
        }
    }

    pub(super) fn transport<'a>(&self, scratch: &'a mut [u8]) -> transport<'a> {
        #[cfg(feature = "native_renderer_baseline")]
        let scratch = if matches!(self.route(), route::conversation | route::save) {
            scratch
        } else {
            &mut scratch[..setup_state_read_bytes]
        };
        let mut state = transport {
            scope: None,
            appearance: None,
            #[cfg(feature = "native_renderer_desktop")]
            desktop: None,
            #[cfg(feature = "native_renderer_sidebar")]
            sidebar: None,
            #[cfg(feature = "native_renderer_conversation")]
            conversation: None,
            #[cfg(feature = "native_renderer_persistence")]
            update: None,
            grants: 0,
            scratch,
        };
        match self {
            Self::setup(launch) => {
                state.scope = launch.state();
                state.grants = launch.granted_services();
            }
            Self::appearance(launch) => {
                state.appearance = launch.state();
                state.grants = launch.granted_services();
            }
            #[cfg(feature = "native_renderer_desktop")]
            Self::desktop(launch) => {
                state.desktop = launch.state();
                state.grants = launch.granted_services();
            }
            #[cfg(feature = "native_renderer_sidebar")]
            Self::sidebar(launch) => {
                state.sidebar = launch.state();
                state.grants = launch.granted_services();
            }
            #[cfg(feature = "native_renderer_conversation")]
            Self::conversation(launch) => {
                state.conversation = launch.state();
                state.grants = launch.granted_services();
            }
            #[cfg(feature = "native_renderer_persistence")]
            Self::update(launch) => {
                state.update = launch.state();
                state.grants = launch.granted_services();
            }
        }
        state
    }

    pub(super) fn granted_services(&self) -> u64 {
        match self {
            Self::setup(launch) => launch.granted_services(),
            Self::appearance(launch) => launch.granted_services(),
            #[cfg(feature = "native_renderer_desktop")]
            Self::desktop(launch) => launch.granted_services(),
            #[cfg(feature = "native_renderer_sidebar")]
            Self::sidebar(launch) => launch.granted_services(),
            #[cfg(feature = "native_renderer_conversation")]
            Self::conversation(launch) => launch.granted_services(),
            #[cfg(feature = "native_renderer_persistence")]
            Self::update(launch) => launch.granted_services(),
        }
    }
}

pub(super) struct transport<'a> {
    pub(super) scope: Option<setup_state_grant>,
    #[cfg(feature = "native_renderer_preferences")]
    appearance: Option<appearance_state_grant>,
    #[cfg(feature = "native_renderer_desktop")]
    desktop: Option<desktop_state_grant>,
    #[cfg(feature = "native_renderer_sidebar")]
    sidebar: Option<sidebar_state_grant>,
    #[cfg(feature = "native_renderer_conversation")]
    conversation: Option<conversation_state_grant>,
    #[cfg(feature = "native_renderer_persistence")]
    update: Option<conversation_update_grant>,
    pub(super) grants: u64,
    pub(super) scratch: &'a mut [u8],
}

impl<'a> transport<'a> {
    /// Both transfers belong to this ANPG update launch. NIL sees immutable
    /// bytes only. Neither operation nor the task owns publication.
    #[cfg(feature = "native_renderer_baseline")]
    #[inline(never)]
    pub(super) fn with_save_inputs<T>(self, run: impl FnOnce(Option<&[u8]>, &[u8]) -> T) -> T {
        use anomalous_native_runtime::renderer_bridge::maximum_baseline_body_bytes as capacity;
        assert_eq!(
            self.grants,
            service::file_read | service::conversation_update_bridge
        );
        let grant = self.update.unwrap().value();
        let scratch = self.scratch;
        assert_eq!(scratch.len(), capacity);
        let mut current = [0; capacity];
        let first = call(
            program_conversation_state_read_operation,
            grant,
            scratch.as_mut_ptr() as u64,
            capacity,
            1,
            0,
        );
        let stored = match (first.status, first.returned_sequence, first.returned_length) {
            (program_status::absent, 1, 0) => None,
            (program_status::ok, 1, bytes) if bytes <= capacity as u64 => {
                let length = bytes as usize;
                current[..length].copy_from_slice(&scratch[..length]);
                Some(&current[..length])
            }
            _ => panic!(),
        };
        scratch.fill(0);
        let second = call(
            program_conversation_update_operation,
            grant,
            scratch.as_mut_ptr() as u64,
            capacity,
            1,
            0,
        );
        assert_eq!(
            (second.status, second.returned_sequence),
            (program_status::ok, 1)
        );
        let length = second.returned_length as usize;
        assert!((1..=capacity).contains(&length));
        let output = run(stored, &scratch[..length]);
        scratch.fill(0);
        current.fill(0);
        output
    }

    pub(super) fn reply_grant(&self) -> Option<u64> {
        let scope = self.scope.map(setup_state_grant::value);
        #[cfg(feature = "native_renderer_preferences")]
        let scope = scope.or_else(|| self.appearance.map(appearance_state_grant::value));
        #[cfg(feature = "native_renderer_desktop")]
        let scope = scope.or_else(|| self.desktop.map(desktop_state_grant::value));
        #[cfg(feature = "native_renderer_sidebar")]
        let scope = scope.or_else(|| self.sidebar.map(sidebar_state_grant::value));
        #[cfg(feature = "native_renderer_conversation")]
        let scope = scope.or_else(|| self.conversation.map(conversation_state_grant::value));
        #[cfg(feature = "native_renderer_persistence")]
        let scope = scope.or_else(|| self.update.map(conversation_update_grant::value));
        scope.filter(|_| self.grants & service::renderer_reply_write != 0)
    }

    #[cfg(feature = "native_renderer_preferences")]
    pub(super) fn bind_appearance(self, edition_identity: [u8; 32]) -> preference_reader<'a> {
        assert_eq!(self.scratch.len(), appearance_state_read_bytes);
        preference_reader {
            edition_identity,
            grant: self
                .appearance
                .filter(|_| self.grants & service::appearance_state_read != 0)
                .map(appearance_state_grant::value),
            #[cfg(feature = "native_renderer_desktop")]
            preference: preference_kind::appearance,
            #[cfg(feature = "native_renderer_desktop")]
            operation: program_appearance_state_read_operation,
            scratch: self.scratch,
        }
    }

    #[cfg(feature = "native_renderer_desktop")]
    pub(super) fn bind_desktop(self, edition_identity: [u8; 32]) -> preference_reader<'a> {
        assert_eq!(self.scratch.len(), desktop_state_read_bytes);
        preference_reader {
            edition_identity,
            grant: self
                .desktop
                .filter(|_| self.grants & service::desktop_state_read != 0)
                .map(desktop_state_grant::value),
            preference: preference_kind::desktop,
            operation: program_desktop_state_read_operation,
            scratch: self.scratch,
        }
    }

    #[cfg(feature = "native_renderer_sidebar")]
    pub(super) fn bind_sidebar(self, edition_identity: [u8; 32]) -> preference_reader<'a> {
        assert_eq!(self.scratch.len(), sidebar_state_read_bytes);
        preference_reader {
            edition_identity,
            grant: self
                .sidebar
                .filter(|_| self.grants & service::sidebar_state_read != 0)
                .map(sidebar_state_grant::value),
            preference: preference_kind::sidebar,
            operation: program_sidebar_state_read_operation,
            scratch: self.scratch,
        }
    }

    #[cfg(feature = "native_renderer_conversation")]
    pub(super) fn bind_conversation(self, edition_identity: [u8; 32]) -> preference_reader<'a> {
        assert_eq!(
            self.scratch.len(),
            if cfg!(feature = "native_renderer_baseline") {
                anomalous_native_runtime::renderer_bridge::maximum_baseline_body_bytes
            } else {
                conversation_state_read_bytes
            }
        );
        #[cfg(feature = "native_renderer_persistence")]
        if let Some(update) = self.update {
            return preference_reader {
                edition_identity,
                grant: (self.grants & service::conversation_update_bridge
                    == service::conversation_update_bridge)
                    .then_some(update.value()),
                preference: preference_kind::conversation,
                operation: program_conversation_update_operation,
                scratch: self.scratch,
            };
        }
        preference_reader {
            edition_identity,
            grant: self
                .conversation
                .filter(|_| self.grants & service::conversation_state_read != 0)
                .map(conversation_state_grant::value),
            preference: preference_kind::conversation,
            operation: program_conversation_state_read_operation,
            scratch: self.scratch,
        }
    }

    pub(super) fn bind(self, edition_identity: [u8; 32]) -> scoped_reader<'a> {
        assert_eq!(self.scratch.len(), setup_state_read_bytes);
        scoped_reader {
            edition_identity,
            reader: self
                .scope
                .filter(|_| self.grants & service::setup_state_read != 0)
                .map(|grant| sector_reader {
                    grant,
                    scratch: self.scratch,
                }),
        }
    }
}

pub(super) struct scoped_reader<'a> {
    edition_identity: [u8; 32],
    reader: Option<sector_reader<'a>>,
}

impl setup_state_provider for scoped_reader<'_> {
    fn read(
        &mut self,
        request: setup_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, service_error> {
        if request.edition_identity() != self.edition_identity || request.sequence() != 1 {
            return Err(service_error::refused);
        }
        let mut reader = self.reader.take().ok_or(service_error::refused)?;
        let snapshot =
            recover(&mut reader, setup_identity()).map_err(|_| service_error::refused)?;
        let Some(bytes) = snapshot.snapshot() else {
            return Ok(None);
        };
        let out = destination
            .get_mut(..bytes.len())
            .ok_or(service_error::refused)?;
        out.copy_from_slice(bytes);
        Ok(Some(bytes.len()))
    }
}

struct sector_reader<'a> {
    grant: setup_state_grant,
    scratch: &'a mut [u8],
}

impl sector_io for sector_reader<'_> {
    fn read_sector(&mut self, sector: u64, out: &mut [u8; sector_size]) -> Result<(), io_error> {
        let scratch = &mut self.scratch[..sector_size];
        let reply = call(
            program_setup_sector_read_operation,
            self.grant.value(),
            scratch.as_mut_ptr() as u64,
            sector_size,
            sector,
            0,
        );
        let result = if (reply.status, reply.returned_sequence, reply.returned_length)
            == (program_status::ok, sector, sector_size as u64)
        {
            out.copy_from_slice(scratch);
            Ok(())
        } else {
            Err(io_error::failed)
        };
        scratch.fill(0);
        result
    }

    fn write_sector(&mut self, _: u64, _: &[u8; sector_size]) -> Result<(), io_error> {
        Err(io_error::failed)
    }

    fn flush(&mut self) -> Result<(), io_error> {
        Err(io_error::failed)
    }
}

pub(super) struct staged_reply<'a> {
    edition_identity: [u8; 32],
    grant: Option<u64>,
    scratch: &'a mut [u8],
    bytes: usize,
}

impl<'a> staged_reply<'a> {
    pub(super) fn new(
        edition_identity: [u8; 32],
        grant: Option<u64>,
        scratch: &'a mut [u8],
        #[cfg(feature = "native_renderer_preferences")] output_bytes: usize,
    ) -> Self {
        #[cfg(not(feature = "native_renderer_preferences"))]
        let output_bytes = output_budget as usize;
        Self {
            edition_identity,
            grant,
            scratch: &mut scratch[..output_bytes],
            bytes: 0,
        }
    }

    pub(super) const fn bytes(&self) -> usize {
        self.bytes
    }

    pub(super) fn finish(self, outcome: Result<i64, error>) -> (Result<i64, error>, u64, usize) {
        let result = match (outcome, self.grant, self.bytes) {
            (Ok(0), Some(grant), bytes) if bytes != 0 => {
                let reply = call(
                    program_renderer_reply_write_operation,
                    grant,
                    self.scratch.as_ptr() as u64,
                    bytes,
                    1,
                    0,
                );
                if (reply.status, reply.returned_sequence, reply.returned_length)
                    == (program_status::ok, 1, bytes as u64)
                {
                    (Ok(0), 1, bytes)
                } else {
                    (Err(error::service), 0, 0)
                }
            }
            (Ok(0), _, _) => (Err(error::service), 0, 0),
            #[cfg(feature = "native_renderer_baseline")]
            (Ok(42), _, _) => (Ok(42), 0, 0),
            (Ok(_), _, bytes) if bytes != 0 => (Err(error::service), 0, 0),
            (outcome, _, _) => (outcome, 0, 0),
        };
        self.scratch.fill(0);
        result
    }
}

impl console_sink for staged_reply<'_> {
    fn write(&mut self, request: console_request<'_>) -> Result<(), service_error> {
        let bytes = request.bytes();
        if self.grant.is_none()
            || self.bytes != 0
            || request.edition_identity() != self.edition_identity
            || request.sequence() != 1
            || bytes.is_empty()
            || validate_renderer_text(bytes).is_err()
        {
            return Err(service_error::refused);
        }
        let out = self
            .scratch
            .get_mut(..bytes.len())
            .ok_or(service_error::refused)?;
        out.copy_from_slice(bytes);
        self.bytes = bytes.len();
        Ok(())
    }
}

#[cfg(feature = "native_renderer_preferences")]
pub(super) struct preference_reader<'a> {
    edition_identity: [u8; 32],
    grant: Option<u64>,
    #[cfg(feature = "native_renderer_desktop")]
    preference: preference_kind,
    #[cfg(feature = "native_renderer_desktop")]
    operation: u64,
    scratch: &'a mut [u8],
}

#[cfg(feature = "native_renderer_preferences")]
impl preference_state_provider for preference_reader<'_> {
    fn read(
        &mut self,
        request: preference_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, service_error> {
        #[cfg(not(feature = "native_renderer_desktop"))]
        let (preference, operation) = (
            preference_kind::appearance,
            program_appearance_state_read_operation,
        );
        #[cfg(feature = "native_renderer_desktop")]
        let (preference, operation) = (self.preference, self.operation);
        if request.edition_identity() != self.edition_identity
            || request.sequence() != 1
            || request.preference() != preference
        {
            return Err(service_error::refused);
        }
        let grant = self.grant.take().ok_or(service_error::refused)?;
        #[cfg(all(
            feature = "native_renderer_persistence",
            not(feature = "native_renderer_baseline")
        ))]
        if operation == program_conversation_update_operation {
            // Both effects consume the same transfer page. Preserve the first
            // input only for the duration of reconciliation in this task.
            let mut current = [0; conversation_state_read_bytes];
            let result = self.read_update(grant, &mut current, destination);
            current.fill(0);
            self.scratch.fill(0);
            return result;
        }
        let reply = call(
            operation,
            grant,
            self.scratch.as_mut_ptr() as u64,
            self.scratch.len(),
            1,
            0,
        );
        let result = match (reply.status, reply.returned_sequence, reply.returned_length) {
            (program_status::absent, 1, 0) => Ok(None),
            (program_status::ok, 1, length) if length <= self.scratch.len() as u64 => {
                let length = length as usize;
                destination
                    .get_mut(..length)
                    .map_or(Err(service_error::refused), |bytes| {
                        bytes.copy_from_slice(&self.scratch[..length]);
                        Ok(Some(length))
                    })
            }
            _ => Err(service_error::refused),
        };
        self.scratch.fill(0);
        result
    }
}

#[cfg(all(
    feature = "native_renderer_persistence",
    not(feature = "native_renderer_baseline")
))]
impl preference_reader<'_> {
    fn read_update(
        &mut self,
        grant: u64,
        current: &mut [u8; conversation_state_read_bytes],
        destination: &mut [u8],
    ) -> Result<Option<usize>, service_error> {
        use anomalous_native_runtime::{
            conversation_update::reconcile, renderer_bridge::maximum_persistence_body_bytes,
        };

        let snapshot = call(
            program_conversation_state_read_operation,
            grant,
            self.scratch.as_mut_ptr() as u64,
            self.scratch.len(),
            1,
            0,
        );
        let current = match (
            snapshot.status,
            snapshot.returned_sequence,
            snapshot.returned_length,
        ) {
            (program_status::absent, 1, 0) => None,
            (program_status::ok, 1, length) if length <= self.scratch.len() as u64 => {
                let length = length as usize;
                current[..length].copy_from_slice(&self.scratch[..length]);
                Some(&current[..length])
            }
            _ => return Err(service_error::refused),
        };
        self.scratch.fill(0);
        let proposal = call(
            program_conversation_update_operation,
            grant,
            self.scratch.as_mut_ptr() as u64,
            self.scratch.len(),
            1,
            0,
        );
        if (proposal.status, proposal.returned_sequence) != (program_status::ok, 1)
            || !(1..=maximum_persistence_body_bytes as u64).contains(&proposal.returned_length)
        {
            return Err(service_error::refused);
        }
        let patch = &self.scratch[..proposal.returned_length as usize];
        let out = destination.try_into().map_err(|_| service_error::refused)?;
        reconcile(current, patch, out)
            .map(Some)
            .map_err(|_| service_error::refused)
    }
}
