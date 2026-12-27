//! Renderer requests and private setup replies on the opt-in COM2 path.

use super::super::super::arena_profile::setup_arena_bases as arena_bases;
pub(super) use super::super::super::arena_profile::setup_bridge_code_pages as program_code_pages;
use super::super::super::native_storage_device::{device, extent_sectors, sector_bytes};
use super::*;
use anomalous_native_runtime::{
    execution_report::{reason, report, report_bytes, status},
    manifest_report::console_scratch_offset,
    program_renderer_reply_write_operation as reply_write,
    program_setup_sector_read_operation as sector_read,
    renderer_bridge::{
        self, maximum_body_bytes, session, session_action, session_frame_limit,
        status as wire_status,
    },
    validate_renderer_text,
};

#[cfg(feature = "native_renderer_preferences_test")]
#[path = "native_renderer_appearance.rs"]
mod appearance;
#[cfg(feature = "native_renderer_conversation_test")]
#[path = "native_renderer_conversation.rs"]
mod conversation;
#[cfg(feature = "native_renderer_desktop_test")]
#[path = "native_renderer_desktop.rs"]
mod desktop;
#[cfg(feature = "native_renderer_persistence_test")]
#[path = "native_renderer_persistence.rs"]
mod persistence;
#[cfg(feature = "native_renderer_sidebar_test")]
#[path = "native_renderer_sidebar.rs"]
mod sidebar;
#[cfg(feature = "native_renderer_desktop_test")]
#[path = "native_renderer_snapshot.rs"]
mod snapshot;
#[cfg(feature = "native_renderer_baseline_test")]
#[path = "native_renderer_window.rs"]
mod window;

#[cfg(not(feature = "native_renderer_preferences_test"))]
const reply_capacity: usize = maximum_body_bytes;
#[cfg(all(
    feature = "native_renderer_preferences_test",
    not(feature = "native_renderer_sidebar_test")
))]
const reply_capacity: usize = renderer_bridge::maximum_wide_body_bytes;
#[cfg(feature = "native_renderer_persistence_test")]
const reply_capacity: usize = renderer_bridge::selected_body_bytes;
#[cfg(all(
    feature = "native_renderer_sidebar_test",
    not(feature = "native_renderer_persistence_test")
))]
const reply_capacity: usize = renderer_bridge::maximum_extended_body_bytes;
#[cfg(not(feature = "native_renderer_baseline_test"))]
const _: () = assert!(
    console_scratch_offset + reply_capacity <= paging::page_size as usize
        && reply_capacity <= maximum_write_bytes
);

pub(super) const arena_bytes: u64 = if cfg!(feature = "native_renderer_baseline_test") {
    480 * 4096
} else {
    1_310_720
};
pub(super) const stack_bytes: u64 = if cfg!(feature = "native_renderer_baseline_test") {
    320 * 4096
} else {
    1_048_576
};
pub(super) const expected_data_frames: usize =
    (program_code_pages + (arena_bytes + stack_bytes) / paging::page_size + 6) as usize;
pub(super) const setup_grants: u64 = service::setup_state_read | service::renderer_reply_write;
const extent_start: u64 = 8;
const read_trace: u64 = 0x12345;
const sector_read_mask: u64 = (1 << extent_sectors) - 1;
const count: usize = 2;
const setup_fuel: u64 = 2048;
const setup_edition_length: u64 = 42_471;
const setup_denied_ceiling: u64 = 0x80;
const setup_full_ceiling: u64 = 0x81;

pub(super) fn scenario(index: usize) -> scenario_profile {
    scenario_profile {
        base: *arena_bases
            .get(index)
            .unwrap_or_else(|| fail("setup_bridge_scenario")),
        console_handle: 0,
        granted_services: service::file_read
            | if index == 0 {
                service::setup_state_read
            } else {
                setup_grants
            },
        edition_handle: 0x41 + index as u64,
        edition_length: setup_edition_length,
        arguments: b"fuel=2048",
        source_fnv: 0xfe65c66cdac715b0,
        source_name: b"opt/anomalous-renderer-setup",
        state_handle: Some(0x83 + index as u64),
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum route {
    setup,
    #[cfg(feature = "native_renderer_preferences_test")]
    appearance,
    #[cfg(feature = "native_renderer_desktop_test")]
    desktop,
    #[cfg(feature = "native_renderer_sidebar_test")]
    sidebar,
    #[cfg(feature = "native_renderer_conversation_test")]
    conversation,
    #[cfg(feature = "native_renderer_persistence_test")]
    save,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum reply_format {
    original,
    wide,
    #[cfg(feature = "native_renderer_sidebar_test")]
    extended,
    #[cfg(feature = "native_renderer_persistence_test")]
    persistent,
}

impl reply_format {
    fn body_limit(self, route: route) -> usize {
        match (route, self) {
            (route::setup, _) => maximum_body_bytes,
            #[cfg(feature = "native_renderer_preferences_test")]
            (_, Self::original) => maximum_body_bytes,
            #[cfg(feature = "native_renderer_sidebar_test")]
            (route::desktop | route::sidebar, Self::extended) => {
                renderer_bridge::maximum_extended_body_bytes
            }
            #[cfg(feature = "native_renderer_conversation_test")]
            (route::conversation, Self::extended) => renderer_bridge::maximum_extended_body_bytes,
            #[cfg(feature = "native_renderer_persistence_test")]
            (route::conversation | route::save, Self::persistent) => reply_capacity,
            #[cfg(feature = "native_renderer_persistence_test")]
            (route::desktop | route::sidebar, Self::persistent) => {
                renderer_bridge::maximum_extended_body_bytes
            }
            #[cfg(feature = "native_renderer_preferences_test")]
            _ => renderer_bridge::maximum_wide_body_bytes,
        }
    }
}

impl route {
    fn uses_device(self, _format: reply_format) -> bool {
        #[cfg(feature = "native_renderer_persistence_test")]
        if _format == reply_format::persistent && matches!(self, Self::conversation | Self::save) {
            return true;
        }
        self == Self::setup
    }

    #[cfg(feature = "native_renderer_conversation_test")]
    fn reads_conversation(self) -> bool {
        #[cfg(feature = "native_renderer_persistence_test")]
        if self == Self::save {
            return true;
        }
        self == Self::conversation
    }
}

pub(super) struct boot_context {
    #[cfg(feature = "native_renderer_baseline_test")]
    history_page: usize,
    #[cfg(feature = "native_renderer_persistence_test")]
    proposal: persistence::proposal,
    #[cfg(feature = "native_renderer_baseline_test")]
    staging: &'static mut [u8],
    #[cfg(feature = "native_renderer_baseline_test")]
    validating: bool,
    format: reply_format,
    #[cfg(not(feature = "native_renderer_baseline_test"))]
    body: [u8; reply_capacity],
    #[cfg(feature = "native_renderer_baseline_test")]
    body: &'static mut [u8; reply_capacity],
    device: Option<device>,
    first_launch: usize,
    route: route,
}

impl boot_context {
    pub(super) fn scenario(&self, index: usize) -> scenario_profile {
        let selected = launch_scenario(index, self.first_launch, self.route);
        #[cfg(feature = "native_renderer_sidebar_test")]
        let extended = self.format == reply_format::extended;
        #[cfg(feature = "native_renderer_persistence_test")]
        let extended = extended || self.format == reply_format::persistent;
        #[cfg(feature = "native_renderer_persistence_test")]
        if self.format == reply_format::persistent && self.route.reads_conversation() {
            return scenario_profile {
                arguments: if cfg!(feature = "native_renderer_baseline_test")
                    && self.route == route::save
                {
                    renderer_bridge::save_arguments
                } else {
                    renderer_bridge::selected_arguments
                },
                ..selected
            };
        }
        #[cfg(feature = "native_renderer_sidebar_test")]
        if extended && matches!(self.route, route::desktop | route::sidebar) {
            return scenario_profile {
                arguments: renderer_bridge::extended_arguments,
                ..selected
            };
        }
        selected
    }
}

fn launch_scenario(index: usize, first_launch: usize, route: route) -> scenario_profile {
    // The handles are local to this boot's controller and never come from
    // renderer-supplied IDs. A bounded launch pair stays in disjoint ranges.
    let pairs = if cfg!(feature = "native_renderer_baseline_test") {
        2
    } else {
        1
    };
    let batch = session_frame_limit * count * pairs;
    let batches = if cfg!(feature = "native_renderer_baseline_test") {
        renderer_bridge::maximum_renewals + 1
    } else {
        1
    };
    if first_launch >= batch * batches || !first_launch.is_multiple_of(count) {
        fail("setup_bridge_launch_ordinal");
    }
    let mut selected = match route {
        route::setup => scenario(index),
        #[cfg(feature = "native_renderer_preferences_test")]
        route::appearance => appearance::scenario(index),
        #[cfg(feature = "native_renderer_desktop_test")]
        route::desktop => desktop::scenario(index),
        #[cfg(feature = "native_renderer_sidebar_test")]
        route::sidebar => sidebar::scenario(index),
        #[cfg(feature = "native_renderer_conversation_test")]
        route::conversation => conversation::scenario(index),
        #[cfg(feature = "native_renderer_persistence_test")]
        route::save => {
            let mut selected = conversation::scenario(index);
            #[cfg(feature = "native_renderer_baseline_test")]
            {
                selected.edition_length = persistence::save_length;
                selected.source_name = persistence::save_name;
                selected.source_fnv = persistence::save_fnv;
            }
            if index != 0 {
                selected.granted_services |= service::conversation_update;
            }
            selected
        }
    };
    // Edition and state ranges start at 0x41 and 0x83. Keep the first
    // batch unchanged and move both ranges together for later launches.
    // The ordinal never resets, even on an early renewal.
    const _: () = assert!(session_frame_limit * count * 2 <= 0x83 - 0x41);
    let offset = (first_launch / batch * 256 + first_launch % batch) as u64;
    selected.edition_handle += offset;
    selected.state_handle = selected.state_handle.map(|handle| handle + offset);
    selected
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct observation {
    sector_attempts: u64,
    sector_read_mask: u64,
    sector_reads: u64,
    sector_trace: u64,
    reply_attempts: u64,
    rejected: u64,
    body_length: usize,
    #[cfg(feature = "native_renderer_preferences_test")]
    appearance: appearance::observation,
    #[cfg(feature = "native_renderer_desktop_test")]
    desktop: snapshot::observation,
    #[cfg(feature = "native_renderer_sidebar_test")]
    sidebar: snapshot::observation,
    #[cfg(feature = "native_renderer_conversation_test")]
    conversation: snapshot::observation,
    #[cfg(feature = "native_renderer_persistence_test")]
    proposal: snapshot::observation,
    #[cfg(feature = "native_renderer_persistence_test")]
    volume_reads: u64,
    #[cfg(feature = "native_renderer_baseline_test")]
    damaged_page: bool,
}

impl observation {
    fn read_complete(&self) -> bool {
        self.sector_attempts == extent_sectors
            && self.sector_reads == extent_sectors
            && self.sector_read_mask == sector_read_mask
            && self.sector_trace == read_trace
    }

    fn staged(&self) -> u64 {
        u64::from(self.body_length != 0)
    }
}

pub(super) struct binding {
    #[cfg(feature = "native_renderer_baseline_test")]
    history_page: usize,
    #[cfg(feature = "native_renderer_persistence_test")]
    proposal_len: usize,
    owner: task_identity,
    handle: Option<u64>,
    grants: u64,
    sector_page: u64,
    reply_address: u64,
    device: *mut device,
    route: route,
    format: reply_format,
    #[cfg(not(feature = "native_renderer_baseline_test"))]
    body: [u8; reply_capacity],
    #[cfg(feature = "native_renderer_baseline_test")]
    body: &'static mut [u8],
    #[cfg(feature = "native_renderer_preferences_test")]
    appearance: Option<appearance::snapshot>,
    seen: observation,
}

impl binding {
    pub(super) fn new(
        selected: scenario_profile,
        owner: task_identity,
        context: &mut boot_context,
    ) -> Self {
        #[cfg(feature = "native_renderer_persistence_test")]
        let proposal = if selected.granted_services & service::conversation_update != 0 {
            context.proposal.bytes()
        } else {
            &[]
        };
        #[cfg(feature = "native_renderer_baseline_test")]
        let proposal = if context.validating
            && selected.granted_services & service::conversation_state_read != 0
        {
            context.proposal.bytes()
        } else {
            proposal
        };
        #[cfg(feature = "native_renderer_baseline_test")]
        let body = {
            let staging = core::mem::take(&mut context.staging);
            if staging.len() != reply_capacity || staging.iter().any(|&byte| byte != 0) {
                fail("renderer_staging_owner");
            }
            staging[..proposal.len()].copy_from_slice(proposal);
            staging
        };
        #[cfg(not(feature = "native_renderer_baseline_test"))]
        let body = [0; reply_capacity];
        #[cfg(all(
            feature = "native_renderer_persistence_test",
            not(feature = "native_renderer_baseline_test")
        ))]
        let body = {
            // The proposal is consumed and scrubbed before any reply can be staged.
            let mut body = body;
            body[..proposal.len()].copy_from_slice(proposal);
            body
        };
        Self {
            #[cfg(feature = "native_renderer_persistence_test")]
            proposal_len: proposal.len(),
            #[cfg(feature = "native_renderer_baseline_test")]
            history_page: context.history_page,
            owner,
            handle: selected.state_handle,
            grants: selected.granted_services & !service::file_read,
            sector_page: selected.base + arena_bytes
                - if cfg!(feature = "native_renderer_baseline_test") {
                    reply_capacity as u64
                } else {
                    paging::page_size
                },
            reply_address: selected.base + console_scratch_offset as u64,
            device: if context.route.uses_device(context.format) {
                context
                    .device
                    .as_mut()
                    .map_or(ptr::null_mut(), ptr::from_mut)
            } else {
                ptr::null_mut()
            },
            route: context.route,
            format: context.format,
            body,
            #[cfg(feature = "native_renderer_preferences_test")]
            appearance: (selected.granted_services & service::appearance_state_read != 0)
                .then(appearance::snapshot::capture),
            seen: observation::default(),
        }
    }

    pub(super) fn close(&mut self) {
        self.handle = None;
        self.grants = 0;
        self.device = ptr::null_mut();
        #[cfg(feature = "native_renderer_preferences_test")]
        {
            if let Some(snapshot) = &mut self.appearance {
                snapshot.clear();
            }
            self.appearance = None;
        }
    }

    // The caller has validated the report and retired the task. Keep one
    // response in the controller, never a full copy in each launch record.
    pub(super) fn retire_reply(&mut self, context: &mut boot_context) -> observation {
        if self.route != context.route
            || self.format != context.format
            || context.body.iter().any(|&byte| byte != 0)
        {
            fail("setup_bridge_reply_owner");
        }
        let length = self.seen.body_length;
        context.body[..length].copy_from_slice(&self.body[..length]);
        scrub(&mut self.body[..]);
        #[cfg(feature = "native_renderer_baseline_test")]
        {
            context.staging = core::mem::take(&mut self.body);
        }
        core::mem::take(&mut self.seen)
    }
}

pub(super) fn gate(state: &mut program, frame: scheduler_frame) -> (u64, u64, u64) {
    let result = match frame.accumulator {
        sector_read => {
            state.completion.seen.sector_attempts += 1;
            read_state_sector(state, frame)
        }
        reply_write => {
            state.completion.seen.reply_attempts += 1;
            stage_reply(state, frame)
        }
        #[cfg(feature = "native_renderer_preferences_test")]
        anomalous_native_runtime::program_appearance_state_read_operation => {
            state.completion.seen.appearance.attempts += 1;
            appearance::read(state, frame)
        }
        #[cfg(feature = "native_renderer_desktop_test")]
        anomalous_native_runtime::program_desktop_state_read_operation => {
            state.completion.seen.desktop.attempts += 1;
            snapshot::read(state, frame, route::desktop)
        }
        #[cfg(feature = "native_renderer_sidebar_test")]
        anomalous_native_runtime::program_sidebar_state_read_operation => {
            state.completion.seen.sidebar.attempts += 1;
            snapshot::read(state, frame, route::sidebar)
        }
        #[cfg(feature = "native_renderer_conversation_test")]
        anomalous_native_runtime::program_conversation_state_read_operation => {
            state.completion.seen.conversation.attempts += 1;
            snapshot::read(state, frame, route::conversation)
        }
        #[cfg(feature = "native_renderer_persistence_test")]
        anomalous_native_runtime::program_conversation_update_operation => {
            state.completion.seen.proposal.attempts += 1;
            snapshot::read(state, frame, route::save)
        }
        _ => Err(program_status::invalid),
    };
    match result {
        #[cfg(feature = "native_renderer_preferences_test")]
        Ok((sequence, 0))
            if frame.accumulator
                == anomalous_native_runtime::program_appearance_state_read_operation
                && appearance::absent(state) =>
        {
            (program_status::absent, sequence, 0)
        }
        #[cfg(feature = "native_renderer_desktop_test")]
        Ok((sequence, 0))
            if frame.accumulator
                == anomalous_native_runtime::program_desktop_state_read_operation
                && state.completion.seen.desktop.absent() =>
        {
            (program_status::absent, sequence, 0)
        }
        #[cfg(feature = "native_renderer_sidebar_test")]
        Ok((sequence, 0))
            if frame.accumulator
                == anomalous_native_runtime::program_sidebar_state_read_operation
                && state.completion.seen.sidebar.absent() =>
        {
            (program_status::absent, sequence, 0)
        }
        #[cfg(feature = "native_renderer_conversation_test")]
        Ok((sequence, 0))
            if frame.accumulator
                == anomalous_native_runtime::program_conversation_state_read_operation
                && state.completion.seen.conversation.absent() =>
        {
            (program_status::absent, sequence, 0)
        }
        Ok((sequence, length)) => (program_status::ok, sequence, length),
        Err(status) => {
            state.completion.seen.rejected += 1;
            (status, 0, 0)
        }
    }
}

fn authorize(state: &program, frame: scheduler_frame, required: u64) -> Result<(), u64> {
    let scope = &state.completion;
    super::super::super::program_renderer_scope::authorize(
        scope.owner,
        state.identity,
        scope.handle,
        frame.destination_index,
        scope.grants,
        required,
        frame.register_8,
    )
}

fn read_state_sector(state: &mut program, frame: scheduler_frame) -> Result<(u64, u64), u64> {
    authorize(state, frame, service::setup_state_read)?;
    let scope = &mut state.completion;
    let relative = frame.counter;
    if frame.data != sector_bytes as u64
        || relative >= extent_sectors
        || relative != scope.seen.sector_reads
        || scope.seen.sector_attempts != relative + 1
    {
        return Err(program_status::invalid);
    }
    if frame.source_index != scope.sector_page {
        return Err(program_status::bad_address);
    }
    state
        .execution
        .preflight_to_user(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            state.identity,
            scope.sector_page,
            sector_bytes,
        )
        .map_err(|_| program_status::bad_address)?;
    let mut scratch = [0; sector_bytes];
    // SAFETY: Only this authenticated live scope can borrow the controller's
    // unique device. The sole BSP suspends its controller with IF clear and
    // NMI masked while the gate and retained current-task copy run.
    let io = unsafe { scope.device.as_mut() }
        .ok_or(program_status::closed)?
        .read_sector(relative, &mut scratch);
    if io.is_ok() {
        state
            .execution
            .copy_to_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                state.identity,
                scope.sector_page,
                &scratch,
            )
            .unwrap_or_else(|_| fail("setup_bridge_copy_after_preflight"));
    }
    scrub(&mut scratch);
    io.map_err(|_| program_status::unavailable)?;
    scope.seen.sector_reads += 1;
    scope.seen.sector_read_mask |= 1 << relative;
    scope.seen.sector_trace = (scope.seen.sector_trace << 4) | (relative + 1);
    Ok((relative, sector_bytes as u64))
}

fn stage_reply(state: &mut program, frame: scheduler_frame) -> Result<(u64, u64), u64> {
    authorize(state, frame, service::renderer_reply_write)?;
    let scope = &mut state.completion;
    let capacity = scope.format.body_limit(scope.route);
    let read_complete = match scope.route {
        route::setup => scope.seen.read_complete(),
        #[cfg(feature = "native_renderer_preferences_test")]
        route::appearance => scope.seen.appearance.complete(),
        #[cfg(feature = "native_renderer_desktop_test")]
        route::desktop => scope.seen.desktop.complete(),
        #[cfg(feature = "native_renderer_sidebar_test")]
        route::sidebar => scope.seen.sidebar.complete(),
        #[cfg(feature = "native_renderer_conversation_test")]
        route::conversation => scope.seen.conversation.complete(),
        #[cfg(feature = "native_renderer_persistence_test")]
        route::save => scope.seen.conversation.complete() && scope.seen.proposal.complete(),
    };
    if frame.counter != 1
        || !(1..=capacity as u64).contains(&frame.data)
        || scope.seen.reply_attempts != 1
        || !read_complete
    {
        return Err(program_status::invalid);
    }
    if frame.source_index != scope.reply_address {
        return Err(program_status::bad_address);
    }
    let length = frame.data as usize;
    let bytes = &mut scope.body[..length];
    for (index, chunk) in bytes.chunks_mut(maximum_write_bytes).enumerate() {
        if state
            .execution
            .copy_from_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                state.identity,
                scope.reply_address + (index * maximum_write_bytes) as u64,
                chunk,
            )
            .is_err()
        {
            scrub(bytes);
            return Err(program_status::bad_address);
        }
    }
    if validate_renderer_text(bytes).is_err() {
        scrub(bytes);
        return Err(program_status::invalid);
    }
    // The bytes are private to the kernel until the resumed coordinator
    // verifies the execution report and retires the task's mappings/grants.
    scope.seen.body_length = length;
    Ok((1, frame.data))
}

fn scrub(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: Every byte belongs to the caller's exclusive scratch range.
        unsafe { ptr::write_volatile(byte, 0) };
    }
}

fn decode_report(bytes: &[u8; report_bytes], route: route, format: reply_format) -> report<'_> {
    match (route, format) {
        (route::setup, _) => report::decode_setup_state(bytes),
        #[cfg(feature = "native_renderer_preferences_test")]
        (route::appearance, _) => report::decode_appearance(bytes),
        #[cfg(feature = "native_renderer_sidebar_test")]
        (route::desktop, reply_format::extended) => report::decode_desktop_extended(bytes),
        #[cfg(feature = "native_renderer_persistence_test")]
        (route::desktop, reply_format::persistent) => report::decode_desktop_extended(bytes),
        #[cfg(feature = "native_renderer_sidebar_test")]
        (route::sidebar, reply_format::extended) => report::decode_sidebar_extended(bytes),
        #[cfg(feature = "native_renderer_persistence_test")]
        (route::sidebar, reply_format::persistent) => report::decode_sidebar_extended(bytes),
        #[cfg(feature = "native_renderer_conversation_test")]
        (route::conversation, reply_format::extended) => report::decode_conversation(bytes),
        #[cfg(feature = "native_renderer_persistence_test")]
        (route::conversation | route::save, reply_format::persistent) => {
            if cfg!(feature = "native_renderer_baseline_test") {
                if route == route::save {
                    report::decode_save(bytes)
                } else {
                    report::decode_baseline(bytes)
                }
            } else {
                report::decode_persistence(bytes)
            }
        }
        #[cfg(feature = "native_renderer_persistence_test")]
        (route::save, _) => fail("conversation_update_reply_format"),
        #[cfg(feature = "native_renderer_conversation_test")]
        (route::conversation, _) => fail("conversation_reply_format"),
        #[cfg(feature = "native_renderer_desktop_test")]
        (route::desktop, _) => report::decode_desktop(bytes),
        #[cfg(feature = "native_renderer_sidebar_test")]
        (route::sidebar, _) => report::decode_sidebar(bytes),
    }
    .unwrap_or_else(|_| fail("setup_bridge_report_encoding"))
}

pub(super) fn validate_report(state: &mut program) -> ([u8; report_bytes], u64) {
    let mut bytes = [0; report_bytes];
    for (word, chunk) in bytes.chunks_exact_mut(8).enumerate() {
        chunk.copy_from_slice(
            &state
                .execution
                .read_arena(0, word as u64 * 8)
                .unwrap_or_else(|| fail("setup_bridge_report_readback"))
                .to_le_bytes(),
        );
    }
    let scope = &state.completion;
    let route = scope.route;
    let value = decode_report(&bytes, route, scope.format);
    let selected = launch_scenario(state.scenario, 0, route);
    let edition_length = selected.edition_length;
    let edition_reads = edition_length.div_ceil(paging::page_size);
    let seen = &scope.seen;
    // Each task can observe exactly one source. A denied cross-route
    // attempt is evidence of a bad launch even if a later read succeeds.
    #[cfg(feature = "native_renderer_preferences_test")]
    if scope.appearance.is_some()
        || (route != route::setup && seen.sector_attempts != 0)
        || (route != route::appearance && seen.appearance != appearance::observation::default())
    {
        fail("appearance_scope_evidence");
    }
    #[cfg(feature = "native_renderer_desktop_test")]
    if route != route::desktop && seen.desktop != snapshot::observation::default() {
        fail("desktop_cross_scope_evidence");
    }
    #[cfg(feature = "native_renderer_sidebar_test")]
    if route != route::sidebar && seen.sidebar != snapshot::observation::default() {
        fail("sidebar_cross_scope_evidence");
    }
    #[cfg(feature = "native_renderer_conversation_test")]
    if !route.reads_conversation() && seen.conversation != snapshot::observation::default() {
        fail("conversation_cross_scope_evidence");
    }
    #[cfg(feature = "native_renderer_persistence_test")]
    if scope.proposal_len != 0
        || (route != route::save && seen.proposal != snapshot::observation::default())
    {
        fail("conversation_update_cross_scope_evidence");
    }
    let (full_ceiling, denied_ceiling, fuel, read_complete, state_attempts) = match route {
        route::setup => (
            setup_full_ceiling,
            setup_denied_ceiling,
            setup_fuel,
            seen.read_complete(),
            seen.sector_attempts,
        ),
        #[cfg(feature = "native_renderer_preferences_test")]
        route::appearance => (
            appearance::full_ceiling,
            appearance::denied_ceiling,
            anomalous_native_runtime::execution_report::appearance_fuel,
            seen.appearance.complete(),
            seen.appearance.attempts,
        ),
        #[cfg(feature = "native_renderer_desktop_test")]
        route::desktop => (
            desktop::full_ceiling,
            desktop::denied_ceiling,
            anomalous_native_runtime::execution_report::desktop_fuel,
            seen.desktop.complete(),
            seen.desktop.attempts,
        ),
        #[cfg(feature = "native_renderer_sidebar_test")]
        route::sidebar => (
            sidebar::full_ceiling,
            sidebar::denied_ceiling,
            anomalous_native_runtime::execution_report::sidebar_fuel,
            seen.sidebar.complete(),
            seen.sidebar.attempts,
        ),
        #[cfg(feature = "native_renderer_conversation_test")]
        route::conversation => (
            conversation::full_ceiling,
            conversation::denied_ceiling,
            anomalous_native_runtime::execution_report::conversation_fuel,
            seen.conversation.complete(),
            seen.conversation.attempts,
        ),
        #[cfg(feature = "native_renderer_persistence_test")]
        route::save => (
            persistence::save_ceiling,
            persistence::denied_ceiling,
            persistence::save_fuel,
            seen.conversation.complete() && seen.proposal.complete(),
            seen.conversation.attempts + seen.proposal.attempts,
        ),
    };
    let ceiling = if state.scenario == 0 {
        if *seen != observation::default()
            || value.status() != status::admission_refused
            || value.reason() != reason::ceiling
        {
            fail("setup_bridge_denied_report");
        }
        denied_ceiling
    } else {
        if value.required_services() != full_ceiling {
            fail("setup_bridge_admitted_report");
        }
        match value.status() {
            status::returned if value.result() == Some(0) => {
                if !read_complete
                    || seen.reply_attempts != 1
                    || seen.staged() != 1
                    || seen.rejected != 0
                    || value.reason() != reason::none
                {
                    fail("setup_bridge_success_report");
                }
            }
            status::returned | status::execution_refused if seen.staged() == 0 => {
                #[cfg(feature = "native_renderer_desktop_test")]
                if route == route::desktop
                    && (!desktop::validate_failure(&value, &seen.desktop)
                        || seen.reply_attempts != 0
                        || seen.rejected != 0)
                {
                    fail("desktop_failure_report");
                }
                #[cfg(feature = "native_renderer_sidebar_test")]
                if route == route::sidebar
                    && (!sidebar::validate_failure(&value, &seen.sidebar)
                        || seen.reply_attempts != 0
                        || seen.rejected != 0)
                {
                    fail("sidebar_failure_report");
                }
                #[cfg(feature = "native_renderer_conversation_test")]
                if route == route::conversation
                    && (!conversation::validate_failure(&value, &seen.conversation)
                        || seen.reply_attempts != 0
                        || seen.rejected != 0)
                {
                    fail("conversation_failure_report");
                }
                #[cfg(feature = "native_renderer_persistence_test")]
                if route == route::save
                    && (!read_complete
                        || seen.reply_attempts != 0
                        || seen.rejected != 0
                        || !persistence::validate_failure(&value, &seen.conversation))
                {
                    fail("conversation_update_failure_report");
                }
                #[cfg(feature = "native_renderer_preferences_test")]
                if route == route::appearance
                    && (!matches!(value.result(), Some(42 | 43))
                        || !read_complete
                        || seen.reply_attempts != 0
                        || seen.rejected != 0)
                {
                    fail("appearance_failure_report");
                }
            }
            _ => fail("setup_bridge_admitted_report"),
        }
        full_ceiling
    };
    if state.granted[2] != selected.granted_services
        || value.ceiling() != ceiling
        || value.fuel() != fuel
        || value.image_length() != edition_length
        || value.read_calls() != edition_reads
        || value.read_bytes() != edition_length
        || state.calls != edition_reads + state_attempts + seen.reply_attempts + 2
        || state.exits != 1
        || state.invalid != 0
        || value.console_calls() != seen.staged()
        || value.console_bytes() != seen.body_length as u64
        || scope.body[seen.body_length..].iter().any(|byte| *byte != 0)
        || state.console_attempts != 0
        || state.console_rejected != 0
        || state.console.written() != 0
        || state.console.bytes_written() != 0
        || !state.console.is_closed()
        || state.console_scratch.iter().any(|byte| *byte != 0)
        || state.edition_attempts != edition_reads
        || state.edition_rejected != 0
        || state.edition.reads() != edition_reads
        || state.edition.bytes_read() != edition_length
        || state.edition_source_reads != edition_reads
        || !state.edition.is_closed()
        || state.edition_scratch.iter().any(|byte| *byte != 0)
        || state.allocator_service_borrows != 2
        || state.allocator_nested_denials != 1
        || scope.handle.is_some()
        || scope.grants != 0
        || !scope.device.is_null()
    {
        fail("setup_bridge_transport_evidence");
    }
    #[cfg(feature = "native_renderer_preferences_test")]
    let touched = state
        .execution
        .bridge_stack_touched()
        .unwrap_or_else(|| fail("setup_bridge_stack_evidence"));
    #[cfg(not(feature = "native_renderer_preferences_test"))]
    let touched = {
        let first_nonzero = (0..stack_bytes)
            .step_by(8)
            .find(|&offset| {
                state
                    .execution
                    .read_stack(0, offset)
                    .unwrap_or_else(|| fail("setup_bridge_stack_readback"))
                    != 0
            })
            .unwrap_or_else(|| fail("setup_bridge_stack_evidence"));
        stack_bytes - first_nonzero
    };
    (bytes, touched)
}

struct controller {
    image: program_image,
    kernel_cr3: u64,
    bootstrap_stack: u64,
    initial: frame_accounting,
    context: boot_context,
    launches: usize,
    #[cfg(feature = "native_renderer_baseline_test")]
    window: window::presenter,
}

struct exchange {
    method: u32,
    id: u64,
    status: wire_status,
}

impl controller {
    fn exchange(
        &mut self,
        bridge: &mut serial_port,
        serial: &mut serial_port,
        request: exchange,
        in_session: bool,
    ) -> (wire_status, bool) {
        let exchange { method, id, status } = request;
        let first_launch = self.launches;
        let route = match method {
            #[cfg(feature = "native_renderer_preferences_test")]
            renderer_bridge::appearance_get => route::appearance,
            #[cfg(feature = "native_renderer_desktop_test")]
            renderer_bridge::desktop_get => route::desktop,
            #[cfg(feature = "native_renderer_sidebar_test")]
            renderer_bridge::sidebar_load => route::sidebar,
            #[cfg(feature = "native_renderer_conversation_test")]
            renderer_bridge::conversation_load => route::conversation,
            #[cfg(feature = "native_renderer_persistence_test")]
            renderer_bridge::conversation_save => route::save,
            #[cfg(feature = "native_renderer_baseline_test")]
            renderer_bridge::edit_draft
            | renderer_bridge::compose_message
            | renderer_bridge::compose_turn
            | renderer_bridge::compose_stream
            | renderer_bridge::manage_chat
            | renderer_bridge::history_chat
            | renderer_bridge::thread_chat
            | renderer_bridge::assistant_stream
            | renderer_bridge::assistant_reply => route::save,
            _ => route::setup,
        };
        #[cfg(feature = "native_renderer_preferences_test")]
        let status = if status == wire_status::ok
            && !match route {
                route::setup => true,
                route::appearance => appearance::supplied(),
                #[cfg(feature = "native_renderer_desktop_test")]
                route::desktop => desktop::supplied(),
                #[cfg(feature = "native_renderer_sidebar_test")]
                route::sidebar => sidebar::supplied(),
                #[cfg(feature = "native_renderer_conversation_test")]
                route::conversation => conversation::supplied(),
                #[cfg(feature = "native_renderer_persistence_test")]
                route::save => {
                    #[cfg(feature = "native_renderer_baseline_test")]
                    {
                        conversation::supplied()
                            && linux_loader_source::renderer_edition_supplied(
                                persistence::save_length,
                                persistence::save_name,
                            )
                            .unwrap_or_else(|error| fail(error.as_str()))
                    }
                    #[cfg(not(feature = "native_renderer_baseline_test"))]
                    {
                        conversation::supplied()
                    }
                }
            } {
            wire_status::unsupported
        } else {
            status
        };
        // Only the page-aware keyboard and its solicited stream can
        // change secondary history. A legacy patch carries no page identity.
        #[cfg(feature = "native_renderer_baseline_test")]
        let status = if status == wire_status::ok
            && self.window.page() != 0
            && route == route::save
            && !matches!(
                method,
                renderer_bridge::history_chat
                    | renderer_bridge::thread_chat
                    | renderer_bridge::assistant_stream
            ) {
            wire_status::unsupported
        } else {
            status
        };
        let can_run = status == wire_status::ok
            && match route {
                route::setup => self
                    .context
                    .device
                    .as_ref()
                    .is_none_or(|device| !device.is_poisoned()),
                #[cfg(feature = "native_renderer_preferences_test")]
                route::appearance => true,
                #[cfg(feature = "native_renderer_desktop_test")]
                route::desktop => true,
                #[cfg(feature = "native_renderer_sidebar_test")]
                route::sidebar => true,
                #[cfg(feature = "native_renderer_conversation_test")]
                route::conversation => {
                    self.context.format == reply_format::extended
                        || route.uses_device(self.context.format)
                }
                #[cfg(feature = "native_renderer_persistence_test")]
                route::save => self.context.format == reply_format::persistent,
            };
        // No service authority or user mappings survive while waiting for
        // the keyboard. The session is serialized until this request ends.
        #[cfg(feature = "native_renderer_baseline_test")]
        let keyboard = matches!(
            method,
            renderer_bridge::edit_draft
                | renderer_bridge::compose_message
                | renderer_bridge::compose_turn
                | renderer_bridge::compose_stream
                | renderer_bridge::manage_chat
                | renderer_bridge::history_chat
                | renderer_bridge::thread_chat
        );
        #[cfg(feature = "native_renderer_baseline_test")]
        let updated = can_run
            && match method {
                renderer_bridge::assistant_stream => {
                    self.context
                        .proposal
                        .receive_stream(bridge, &mut self.window, id)
                }
                _ if keyboard || method == renderer_bridge::assistant_reply => self
                    .context
                    .proposal
                    .local_update(&mut self.window, method, self.context.device.as_mut()),
                _ => true,
            };
        #[cfg(feature = "native_renderer_baseline_test")]
        let continuing =
            can_run && method == renderer_bridge::thread_chat && self.window.continuing();
        #[cfg(feature = "native_renderer_baseline_test")]
        let switch = if can_run && !continuing {
            self.window.page_request()
        } else {
            None
        };
        #[cfg(feature = "native_renderer_baseline_test")]
        let (route, can_run) = {
            self.context.history_page = self.window.page_request().unwrap_or(self.window.page());
            if switch.is_some() {
                (route::conversation, true)
            } else {
                (route, updated)
            }
        };
        // A terminal keyboard failure cannot be fixed by another request.
        // Distinguish it from an editable refusal without returning text.
        #[cfg(feature = "native_renderer_baseline_test")]
        let status = if keyboard && self.window.keyboard_unavailable() {
            wire_status::unsupported
        } else {
            status
        };
        emit_ready(serial, self.initial, method, id, status, can_run);
        let records = can_run.then(|| self.run_query(route));
        if !in_session {
            mask_final_interrupts();
        }
        if let Some(records) = &records {
            for (index, record) in records.iter().enumerate() {
                emit_scenario(serial, method, id, index, record, &self.context);
                #[cfg(feature = "native_renderer_preferences_test")]
                if route == route::appearance {
                    appearance::emit(serial, id, index, record.completion.appearance);
                }
                #[cfg(feature = "native_renderer_desktop_test")]
                if route == route::desktop {
                    snapshot::emit(serial, id, index, "desktop", record.completion.desktop);
                }
                #[cfg(feature = "native_renderer_sidebar_test")]
                if route == route::sidebar {
                    snapshot::emit(serial, id, index, "sidebar", record.completion.sidebar);
                }
                #[cfg(feature = "native_renderer_conversation_test")]
                if route.reads_conversation() {
                    snapshot::emit(
                        serial,
                        id,
                        index,
                        "conversation",
                        record.completion.conversation,
                    );
                }
                #[cfg(feature = "native_renderer_persistence_test")]
                if route == route::save {
                    snapshot::emit(serial, id, index, "proposal", record.completion.proposal);
                }
            }
            if in_session {
                emit_session_grants(serial, id, first_launch, route);
            }
        }
        let length = records
            .as_ref()
            .map_or(0, |records| records[1].completion.body_length);
        #[cfg(feature = "native_renderer_baseline_test")]
        let readback = (route == route::save && length != 0).then(|| {
            self.context.proposal.stage_candidate(&mut self.context.body[..length]);
            self.context.validating = true;
            let validation = self.run_query(route::conversation);
            self.context.validating = false;
            let admitted = &validation[1].completion;
            let reply_bytes = admitted.body_length;
            let verified = self.context.proposal.matches(&self.context.body[..reply_bytes]);
            if admitted.volume_reads != 0 || (reply_bytes != 0 && !verified) {
                fail("conversation_candidate_mismatch");
            }
            let _ = writeln!(serial, r#"{{"schema":1,"event":"{event_prefix}.candidate_readback","level":"info","request_id":{id},"first_launch":{},"program_tasks":2,"bytes":{length},"reply_bytes":{reply_bytes},"verified":{verified},"resources_restored":true,"authority_revoked":true}}"#, self.context.first_launch);
            validation
        });
        #[cfg(not(feature = "native_renderer_baseline_test"))]
        let readback: Option<[program_record; count]> = None;
        let length = readback
            .as_ref()
            .map_or(length, |pair| pair[1].completion.body_length);
        let body = &self.context.body[..length];
        #[cfg(feature = "native_renderer_baseline_test")]
        let (status, body) = if records
            .as_ref()
            .is_some_and(|pair| pair[1].completion.damaged_page)
        {
            (wire_status::service_failure, &body[..0])
        } else {
            (status, body)
        };
        let status = if status == wire_status::ok && body.is_empty() {
            wire_status::service_failure
        } else {
            status
        };
        #[cfg(feature = "native_renderer_baseline_test")]
        let (status, body) = if status == wire_status::ok
            && route.reads_conversation()
            && ((continuing
                && !records
                    .as_ref()
                    .is_some_and(|pair| pair[1].completion.conversation.absent()))
                || !self.window.prepare(body))
        {
            (wire_status::service_failure, &body[..0])
        } else {
            (status, body)
        };
        // run_program has verified the terminal report, withdrawn mappings,
        // restored bootstrap ownership and revoked all task authority.
        #[cfg(feature = "native_renderer_persistence_test")]
        if route == route::save && status == wire_status::ok {
            let device = self
                .context
                .device
                .as_mut()
                .unwrap_or_else(|| fail("conversation_volume_owner"));
            let was_absent = records
                .as_ref()
                .is_some_and(|pair| pair[1].completion.conversation.absent());
            if persistence::commit(
                serial,
                id,
                device,
                body,
                was_absent,
                #[cfg(feature = "native_renderer_baseline_test")]
                self.context.history_page,
            ) {
                self.context.proposal.commits += 1;
                #[cfg(feature = "native_renderer_baseline_test")]
                if self.context.history_page != 0 {
                    self.context.proposal.page_commits += 1;
                }
            }
        }
        #[cfg(feature = "native_renderer_baseline_test")]
        let status = if continuing && status == wire_status::ok {
            let source = self.window.page();
            let page = self.context.history_page;
            self.window.finish_page(true, true);
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"{event_prefix}.thread_continued","level":"info","request_id":{id},"source":{source},"page":{page},"verified":true}}"#
            );
            wire_status::thread_continued
        } else if let Some(page) = switch {
            let verified = status == wire_status::ok;
            let previous = self.window.page();
            self.window.finish_page(verified, false);
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"{event_prefix}.history_page","level":"info","request_id":{id},"page":{page},"verified":{verified}}}"#
            );
            if !verified {
                status
            } else if page < previous {
                wire_status::previous_page
            } else {
                wire_status::next_page
            }
        } else {
            if status == wire_status::ok && route.reads_conversation() {
                self.window.present();
            }
            status
        };
        send_reply(bridge, id, status, body, self.context.format);
        scrub(&mut self.context.body[..length]);
        emit_passed(
            serial,
            method,
            id,
            status,
            records.as_ref(),
            readback.as_ref(),
        );
        #[cfg(not(feature = "native_renderer_baseline_test"))]
        let switched = false;
        #[cfg(feature = "native_renderer_baseline_test")]
        let switched = switch.is_some();
        (status, switched)
    }

    fn run_query(&mut self, route: route) -> [program_record; count] {
        let context = &mut self.context;
        context.route = route;
        if route.uses_device(context.format) {
            context.device.get_or_insert_with(acquire_device);
        }
        context.first_launch = self.launches;
        let mut vendor = None;
        let records = core::array::from_fn(|index| {
            let before = context
                .device
                .as_ref()
                .map(device::counters)
                .unwrap_or_default();
            let (observed_vendor, record) = run_program(
                self.image,
                index,
                self.kernel_cr3,
                self.bootstrap_stack,
                self.initial,
                context,
            );
            let after = context
                .device
                .as_ref()
                .map(device::counters)
                .unwrap_or_default();
            let seen = &record.completion;
            let expected_reads = seen.sector_reads;
            #[cfg(feature = "native_renderer_persistence_test")]
            let expected_reads =
                if index == 1 && route.reads_conversation() && route.uses_device(context.format) {
                    seen.volume_reads
                } else {
                    expected_reads
                };
            if (index == 0 && before != after)
                || after.sectors_read.checked_sub(before.sectors_read) != Some(expected_reads)
                || after.sectors_written != before.sectors_written
                || after.flushes != before.flushes
                || (route == route::setup
                    && context.device.as_ref().is_some_and(device::is_poisoned)
                    && seen.staged() != 0)
            {
                fail("setup_bridge_device_evidence");
            }
            if vendor.is_some_and(|vendor| vendor != observed_vendor) {
                fail("setup_bridge_cpu_evidence");
            }
            vendor = Some(observed_vendor);
            record
        });
        self.launches += count;
        records
    }
}

pub(super) fn run(
    image: program_image,
    kernel_cr3: u64,
    bootstrap_stack: u64,
    initial: frame_accounting,
    #[cfg(feature = "native_renderer_baseline_test")] aperture: crate::boot_omen::framebuffer_info,
) -> ! {
    let mut bridge = serial_port::com2();
    bridge.initialize();
    bridge
        .send_raw(&renderer_bridge::ready)
        .unwrap_or_else(|error| fail(error));
    let mut serial = serial_port::com1();
    let mut controller = controller {
        image,
        kernel_cr3,
        bootstrap_stack,
        initial,
        context: boot_context {
            #[cfg(feature = "native_renderer_persistence_test")]
            proposal: persistence::proposal::new(
                #[cfg(feature = "native_renderer_baseline_test")]
                {
                    static mut request: [u8; renderer_bridge::request_bytes + reply_capacity] = [0; renderer_bridge::request_bytes + reply_capacity];
                    // SAFETY: One non-returning controller owns the frame for this boot.
                    unsafe { &mut *ptr::addr_of_mut!(request) }
                }
            ),
            #[cfg(feature = "native_renderer_baseline_test")]
            validating: false,
            #[cfg(feature = "native_renderer_baseline_test")]
            history_page: 0,
            #[cfg(feature = "native_renderer_baseline_test")]
            staging: {
                static mut staging: [u8; reply_capacity] = [0; reply_capacity];
                // SAFETY: The sole controller moves this borrow into one launch
                // at a time and takes it back only after that launch retires.
                unsafe { &mut *ptr::addr_of_mut!(staging) }
            },
            device: None,
            first_launch: 0,
            route: route::setup,
            format: reply_format::original,
            #[cfg(not(feature = "native_renderer_baseline_test"))]
            body: [0; reply_capacity],
            #[cfg(feature = "native_renderer_baseline_test")]
            body: {
                static mut reply: [u8; reply_capacity] = [0; reply_capacity];
                // SAFETY: Sole controller, constructed exactly once on the BSP.
                unsafe { &mut *ptr::addr_of_mut!(reply) }
            },
        },
        launches: 0,
        #[cfg(feature = "native_renderer_baseline_test")]
        // SAFETY: The sole bootstrap controller owns the withdrawn aperture.
        window: unsafe { window::presenter::new(aperture) },
    };
    let first_frame = receive_request(&mut bridge);
    #[cfg(feature = "native_renderer_preferences_test")]
    if let Some((request, session)) = open_preferences_session(&first_frame) {
        run_session(
            &mut controller,
            &mut bridge,
            &mut serial,
            request.id(),
            session,
        );
        finish_boot();
    }
    let first = renderer_bridge::request::decode(&first_frame);
    if let Ok(request) = first
        && let Some(session) = session::open(request)
    {
        run_session(
            &mut controller,
            &mut bridge,
            &mut serial,
            request.id(),
            session,
        );
    } else {
        let request = first.map_or(
            exchange {
                method: 0,
                id: 0,
                status: wire_status::bad_request,
            },
            |request| exchange {
                method: request.method(),
                id: request.id(),
                status: if request.method() == renderer_bridge::setup_get {
                    wire_status::ok
                } else {
                    wire_status::unsupported
                },
            },
        );
        controller.exchange(&mut bridge, &mut serial, request, false);
    }
    finish_boot()
}

#[cfg(feature = "native_renderer_preferences_test")]
fn open_preferences_session(frame: &[u8]) -> Option<(renderer_bridge::request, session)> {
    #[cfg(feature = "native_renderer_baseline_test")]
    if let Ok(request) = renderer_bridge::request::decode_v5(frame) {
        return Some((request, session::open_baseline(request)?));
    }
    #[cfg(all(
        feature = "native_renderer_persistence_test",
        not(feature = "native_renderer_baseline_test")
    ))]
    if let Ok(request) = renderer_bridge::request::decode_v4(frame) {
        return Some((request, session::open_persistence(request)?));
    }
    #[cfg(feature = "native_renderer_sidebar_test")]
    if let Ok(request) = renderer_bridge::request::decode_v3(frame) {
        #[cfg(feature = "native_renderer_conversation_test")]
        let session = session::open_conversation(request)?;
        #[cfg(not(feature = "native_renderer_conversation_test"))]
        let session = session::open_v3(request)?;
        return Some((request, session));
    }
    let request = renderer_bridge::request::decode_v2(frame).ok()?;
    #[cfg(feature = "native_renderer_sidebar_test")]
    let session = session::open_sidebar(request)?;
    #[cfg(all(
        feature = "native_renderer_desktop_test",
        not(feature = "native_renderer_sidebar_test")
    ))]
    let session = session::open_desktop(request)?;
    #[cfg(not(feature = "native_renderer_desktop_test"))]
    let session = session::open_v2(request)?;
    Some((request, session))
}

fn finish_boot() -> ! {
    super::super::super::qemu_exit_success();
    super::super::super::halt_forever()
}

fn run_session(
    controller: &mut controller,
    bridge: &mut serial_port,
    serial: &mut serial_port,
    open_id: u64,
    mut session: session,
) {
    let format = if session.is_v2() {
        reply_format::wide
    } else {
        reply_format::original
    };
    #[cfg(feature = "native_renderer_sidebar_test")]
    let format = if session.is_v3() {
        reply_format::extended
    } else {
        format
    };
    #[cfg(feature = "native_renderer_persistence_test")]
    let format = if session.is_v4() || session.is_v5() {
        reply_format::persistent
    } else {
        format
    };
    controller.context.format = format;
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.session_opened","level":"info","request_id":{open_id},"reply_status":{},"frame_limit":{session_frame_limit}}}"#,
        wire_status::session_opened as u16,
    );
    send_reply(bridge, open_id, wire_status::session_opened, &[], format);
    let mut frames = 0;
    let mut setup_requests = 0;
    #[cfg(feature = "native_renderer_preferences_test")]
    let mut appearance_requests = 0;
    #[cfg(feature = "native_renderer_desktop_test")]
    let mut desktop_requests = 0;
    #[cfg(feature = "native_renderer_sidebar_test")]
    let mut sidebar_requests = 0;
    #[cfg(feature = "native_renderer_conversation_test")]
    let mut conversation_requests = 0;
    #[cfg(feature = "native_renderer_persistence_test")]
    let mut save_requests = 0;
    let mut reply_publications = 0;
    #[cfg(feature = "native_renderer_baseline_test")]
    let mut expected_reply = None;
    let (id, termination) = loop {
        #[cfg(not(feature = "native_renderer_baseline_test"))]
        let frame = receive_request(bridge);
        #[cfg(feature = "native_renderer_baseline_test")]
        let frame = {
            let mut header = [0; renderer_bridge::request_bytes];
            bridge
                .receive_raw_with_idle(&mut header, || controller.window.poll())
                .unwrap_or_else(|error| fail(error));
            header
        };
        #[cfg(not(feature = "native_renderer_persistence_test"))]
        let frame = frame.as_slice();
        #[cfg(feature = "native_renderer_persistence_test")]
        let frame = controller.context.proposal.receive(bridge, format, frame);
        frames += 1;
        let action = session
            .accept(frame)
            .unwrap_or_else(|| fail("setup_bridge_session_state"));
        // Spend the invitation on the very next frame, even if its header
        // is stale or malformed. A load or a new boot cannot revive it.
        #[cfg(feature = "native_renderer_baseline_test")]
        let completing = {
            let expected = expected_reply.take();
            let matches = match action {
                session_action::assistant_reply { id } => expected == Some((id, false)),
                session_action::assistant_stream { id } => expected == Some((id, true)),
                _ => false,
            };
            if expected.is_some() && !matches {
                controller.window.reply_failed();
            }
            matches
        };
        let request = match action {
            session_action::setup_get { id } => {
                setup_requests += 1;
                exchange {
                    method: renderer_bridge::setup_get,
                    id,
                    status: wire_status::ok,
                }
            }
            session_action::appearance_get { id } => {
                #[cfg(feature = "native_renderer_preferences_test")]
                {
                    appearance_requests += 1;
                    exchange {
                        method: renderer_bridge::appearance_get,
                        id,
                        status: wire_status::ok,
                    }
                }
                #[cfg(not(feature = "native_renderer_preferences_test"))]
                exchange {
                    method: renderer_bridge::appearance_get,
                    id,
                    status: wire_status::unsupported,
                }
            }
            #[cfg(feature = "native_renderer_desktop_test")]
            session_action::desktop_get { id } => {
                desktop_requests += 1;
                exchange {
                    method: renderer_bridge::desktop_get,
                    id,
                    status: wire_status::ok,
                }
            }
            #[cfg(feature = "native_renderer_sidebar_test")]
            session_action::sidebar_load { id } => {
                sidebar_requests += 1;
                exchange {
                    method: renderer_bridge::sidebar_load,
                    id,
                    status: wire_status::ok,
                }
            }
            #[cfg(feature = "native_renderer_conversation_test")]
            session_action::conversation_load { id } => {
                conversation_requests += 1;
                exchange {
                    method: renderer_bridge::conversation_load,
                    id,
                    status: wire_status::ok,
                }
            }
            #[cfg(feature = "native_renderer_persistence_test")]
            session_action::conversation_save { id } => {
                save_requests += 1;
                exchange {
                    method: renderer_bridge::conversation_save,
                    id,
                    status: wire_status::ok,
                }
            }
            #[cfg(feature = "native_renderer_baseline_test")]
            session_action::edit_draft { id } | session_action::compose_message { id } => {
                save_requests += 1;
                exchange {
                    method: if matches!(action, session_action::compose_message { .. }) {
                        renderer_bridge::compose_message
                    } else {
                        renderer_bridge::edit_draft
                    },
                    id,
                    status: wire_status::ok,
                }
            }
            #[cfg(feature = "native_renderer_baseline_test")]
            session_action::compose_turn { id }
            | session_action::compose_stream { id }
            | session_action::manage_chat { id }
            | session_action::history_chat { id }
            | session_action::thread_chat { id } => {
                save_requests += 1;
                exchange {
                    method: match action {
                        session_action::compose_stream { .. } => renderer_bridge::compose_stream,
                        session_action::manage_chat { .. } => renderer_bridge::manage_chat,
                        session_action::history_chat { .. } => renderer_bridge::history_chat,
                        session_action::thread_chat { .. } => renderer_bridge::thread_chat,
                        _ => renderer_bridge::compose_turn,
                    },
                    id,
                    // Keep room for a reply and orderly close before arming.
                    status: if session.remaining() >= 2 && id <= u64::MAX - 2 {
                        wire_status::ok
                    } else {
                        wire_status::unsupported
                    },
                }
            }
            #[cfg(feature = "native_renderer_baseline_test")]
            session_action::assistant_reply { id } | session_action::assistant_stream { id } => {
                save_requests += 1;
                exchange {
                    method: if matches!(action, session_action::assistant_stream { .. }) {
                        renderer_bridge::assistant_stream
                    } else {
                        renderer_bridge::assistant_reply
                    },
                    id,
                    status: if completing {
                        wire_status::ok
                    } else {
                        wire_status::service_failure
                    },
                }
            }
            #[cfg(feature = "native_renderer_baseline_test")]
            session_action::reply {
                id,
                status: wire_status::session_opened,
            } => {
                // No service runs. Keep the same device, window, request
                // high-water mark and cumulative launch and commit counts.
                controller.context.proposal.clear();
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"{event_prefix}.session_renewed","level":"info","request_id":{id},"frames":{frames},"frame_limit":{session_frame_limit}}}"#
                );
                send_reply(bridge, id, wire_status::session_opened, &[], format);
                continue;
            }
            session_action::reply {
                id,
                status: wire_status::session_closed,
            } => {
                send_reply(bridge, id, wire_status::session_closed, &[], format);
                break (id, "closed");
            }
            other => {
                // Cargo may unify a wider runtime feature set than the selected
                // kernel image. Never treat an unconfigured action as a query.
                let session_action::reply { id, status } = other else {
                    fail("renderer_unconfigured_route");
                };
                let decoded = match format {
                    reply_format::original => renderer_bridge::request::decode(frame),
                    reply_format::wide => renderer_bridge::request::decode_v2(frame),
                    #[cfg(feature = "native_renderer_sidebar_test")]
                    reply_format::extended => renderer_bridge::request::decode_v3(frame),
                    #[cfg(feature = "native_renderer_persistence_test")]
                    reply_format::persistent => {
                        if cfg!(feature = "native_renderer_baseline_test") {
                            renderer_bridge::request::decode_v5(frame)
                        } else {
                            renderer_bridge::request::decode_v4(frame)
                        }
                    }
                };
                let method = decoded.map_or(0, renderer_bridge::request::method);
                exchange { method, id, status }
            }
        };
        let id = request.id;
        #[cfg(feature = "native_renderer_baseline_test")]
        let draft = matches!(
            request.method,
            renderer_bridge::edit_draft
                | renderer_bridge::compose_message
                | renderer_bridge::compose_turn
                | renderer_bridge::compose_stream
                | renderer_bridge::manage_chat
                | renderer_bridge::history_chat
                | renderer_bridge::thread_chat
        );
        #[cfg(feature = "native_renderer_baseline_test")]
        let streaming = matches!(
            request.method,
            renderer_bridge::compose_stream
                | renderer_bridge::manage_chat
                | renderer_bridge::history_chat
                | renderer_bridge::thread_chat
        );
        #[cfg(feature = "native_renderer_baseline_test")]
        let inference = streaming || request.method == renderer_bridge::compose_turn;
        let (status, _page_request) = controller.exchange(bridge, serial, request, true);
        #[cfg(feature = "native_renderer_baseline_test")]
        if _page_request {
            save_requests -= 1;
            conversation_requests += 1;
        } else if draft && status == wire_status::service_failure {
            controller
                .window
                .edit_refused(session.remaining() > 1 + usize::from(inference));
        } else if inference && status == wire_status::ok && controller.window.waiting() {
            expected_reply = id.checked_add(1).map(|next| (next, streaming));
        } else if completing && status != wire_status::ok {
            controller.window.reply_failed();
        }
        #[cfg(feature = "native_renderer_persistence_test")]
        controller.context.proposal.clear();
        reply_publications += usize::from(status.publishes());
        if session.is_closed() {
            break (id, "frame_limit");
        }
    };
    mask_final_interrupts();
    #[cfg(feature = "native_renderer_baseline_test")]
    controller.window.clear();
    let device = controller.context.device.as_ref().map(device::counters);
    let device_identifications = usize::from(device.is_some());
    let counters = device.unwrap_or_default();
    #[cfg(not(feature = "native_renderer_persistence_test"))]
    let commits = 0;
    #[cfg(feature = "native_renderer_persistence_test")]
    let commits = controller.context.proposal.commits;
    #[cfg(feature = "native_renderer_baseline_test")]
    let writes = {
        let pages = controller.context.proposal.page_commits;
        129 * (commits - pages) + 33 * pages
    };
    #[cfg(not(feature = "native_renderer_baseline_test"))]
    let writes = 7 * commits;
    if counters.sectors_written != writes || counters.flushes != 2 * commits {
        fail("setup_bridge_session_device_evidence");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.session_end","level":"info","request_id":{id},"termination":"{termination}","frames":{frames},"setup_requests":{setup_requests},"program_tasks":{},"device_identifications":{device_identifications},"sector_reads":{},"sector_writes":{},"sector_flushes":{},"reply_publications":{reply_publications},"resources_restored":true,"authority_revoked":true"#,
        controller.launches, counters.sectors_read, counters.sectors_written, counters.flushes,
    );
    #[cfg(feature = "native_renderer_preferences_test")]
    if format != reply_format::original {
        let _ = write!(serial, r#","appearance_requests":{appearance_requests}"#);
        #[cfg(feature = "native_renderer_desktop_test")]
        let _ = write!(serial, r#","desktop_requests":{desktop_requests}"#);
        #[cfg(feature = "native_renderer_sidebar_test")]
        let _ = write!(serial, r#","sidebar_requests":{sidebar_requests}"#);
        #[cfg(feature = "native_renderer_conversation_test")]
        if format != reply_format::wide {
            let _ = write!(
                serial,
                r#","conversation_requests":{conversation_requests}"#
            );
        }
    }
    #[cfg(feature = "native_renderer_persistence_test")]
    if format == reply_format::persistent {
        let _ = write!(
            serial,
            r#","save_requests":{save_requests},"commits":{commits}"#
        );
    }
    let _ = writeln!(serial, "}}");
}

fn acquire_device() -> device {
    // SAFETY: The BSP is alone in the boot proof. The runner attaches a
    // disposable extent on the dedicated secondary-master channel.
    let mut device = unsafe { device::acquire(extent_start) }
        .unwrap_or_else(|_| fail("setup_bridge_device_owner"));
    let geometry = device
        .identify()
        .unwrap_or_else(|_| fail("setup_bridge_device_geometry"));
    if geometry.logical_sector_bytes != sector_bytes as u64 || device.geometry() != Some(geometry) {
        fail("setup_bridge_device_identity");
    }
    device
}

fn receive_request(bridge: &mut serial_port) -> [u8; renderer_bridge::request_bytes] {
    let mut frame = [0; renderer_bridge::request_bytes];
    bridge
        .receive_raw(&mut frame)
        .unwrap_or_else(|error| fail(error));
    frame
}

fn send_reply(
    bridge: &mut serial_port,
    id: u64,
    status: wire_status,
    body: &[u8],
    format: reply_format,
) {
    #[cfg(feature = "native_renderer_sidebar_test")]
    if format == reply_format::extended {
        // Validate the whole frame before exposing its length. The borrowed
        // body is already private and stable for both serial sends.
        let reply = renderer_bridge::extended_reply::try_new(id, status, body)
            .unwrap_or_else(|_| fail("renderer_extended_reply_encoding"));
        bridge
            .send_raw(&reply.encode_header())
            .unwrap_or_else(|error| fail(error));
        if !reply.body().is_empty() {
            bridge
                .send_raw(reply.body())
                .unwrap_or_else(|error| fail(error));
        }
        return;
    }
    #[cfg(feature = "native_renderer_persistence_test")]
    if format == reply_format::persistent {
        // Validate the whole frame before exposing its length. The borrowed
        // body is already private and stable for both serial sends.
        #[cfg(feature = "native_renderer_baseline_test")]
        use renderer_bridge::baseline_reply as selected_reply;
        #[cfg(not(feature = "native_renderer_baseline_test"))]
        use renderer_bridge::persistence_reply as selected_reply;
        let reply = selected_reply::try_new(id, status, body)
            .unwrap_or_else(|_| fail("renderer_persistence_reply_encoding"));
        bridge
            .send_raw(&reply.encode_header())
            .unwrap_or_else(|error| fail(error));
        if !reply.body().is_empty() {
            bridge
                .send_raw(reply.body())
                .unwrap_or_else(|error| fail(error));
        }
        return;
    }
    if format == reply_format::wide {
        let mut reply = renderer_bridge::wide_reply::try_new(id, status, body)
            .unwrap_or_else(|_| fail("appearance_bridge_reply_encoding"))
            .encode();
        bridge.send_raw(&reply).unwrap_or_else(|error| fail(error));
        scrub(&mut reply);
        return;
    }
    let mut reply = renderer_bridge::reply::try_new(id, status, body)
        .unwrap_or_else(|_| fail("setup_bridge_reply_encoding"))
        .encode();
    bridge.send_raw(&reply).unwrap_or_else(|error| fail(error));
    scrub(&mut reply);
}

fn mask_final_interrupts() {
    interrupts::disable_external_interrupts();
    if !interrupts::scheduler_interrupts_are_masked() {
        fail("setup_bridge_final_interrupts");
    }
}

fn emit_session_grants(serial: &mut serial_port, id: u64, first_launch: usize, route: route) {
    let denied = launch_scenario(0, first_launch, route);
    let accepted = launch_scenario(1, first_launch, route);
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.session_grants","level":"info","request_id":{id},"first_launch":{first_launch},"denied_edition_handle":{},"denied_state_handle":{},"accepted_edition_handle":{},"accepted_state_handle":{}}}"#,
        denied.edition_handle,
        denied
            .state_handle
            .unwrap_or_else(|| fail("setup_bridge_denied_handle")),
        accepted.edition_handle,
        accepted
            .state_handle
            .unwrap_or_else(|| fail("setup_bridge_accepted_handle")),
    );
}

fn emit_ready(
    serial: &mut serial_port,
    initial: frame_accounting,
    method: u32,
    id: u64,
    status: wire_status,
    launches: bool,
) {
    let scenarios = if launches { count } else { 0 };
    let table_frames = expected_table_frames();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.ready","level":"info","method":{method},"request_id":{id},"request_status":{},"scenarios":{scenarios},"code_pages":{program_code_pages},"program_pages":{program_code_pages},"descriptor_bytes":{program_startup_size},"arena_pages":{},"arena_bytes":{arena_bytes},"stack_pages":{},"stack_bytes":{stack_bytes},"mappings":4,"data_frames":{expected_data_frames},"table_frames":{table_frames},"leases":{expected_leases},"free_frames":{},"edition_mapped":false}}"#,
        status as u16,
        arena_bytes / paging::page_size,
        stack_bytes / paging::page_size,
        initial.free,
    );
}

fn emit_passed(
    serial: &mut serial_port,
    method: u32,
    id: u64,
    status: wire_status,
    records: Option<&[program_record; count]>,
    readback: Option<&[program_record; count]>,
) {
    let seen = readback.or(records).map(|pair| &pair[1].completion);
    let admission_refused = u64::from(records.is_some()) + u64::from(readback.is_some());
    let tasks = count as u64 * admission_refused;
    let pairs = records.into_iter().chain(readback);
    let reads = pairs
        .clone()
        .flatten()
        .map(|record| record.edition_reads)
        .sum::<u64>();
    let attempts = pairs
        .clone()
        .map(|pair| pair[1].completion.reply_attempts)
        .sum::<u64>();
    let staged = pairs.map(|pair| pair[1].completion.staged()).sum::<u64>();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.passed","level":"info","method":{method},"request_id":{id},"reply_status":{},"reply_bytes":{},"program_tasks":{tasks},"editions_executed":{admission_refused},"admission_refused":{admission_refused},"edition_reads":{},"sector_reads":{},"sector_writes":0,"sector_flushes":0,"reply_attempts":{},"replies_staged":{},"reply_publications":{},"resources_restored":true,"authority_revoked":true}}"#,
        status as u16,
        if status.publishes() {
            seen.map_or(0, |seen| seen.body_length)
        } else {
            0
        },
        reads,
        seen.map_or(0, |seen| seen.sector_reads),
        attempts,
        staged,
        u64::from(status.publishes()),
    );
}

fn emit_scenario(
    serial: &mut serial_port,
    method: u32,
    id: u64,
    index: usize,
    record: &program_record,
    context: &boot_context,
) {
    let route = context.route;
    let selected = context.scenario(index);
    if record.granted != record.stated || record.granted[2] != selected.granted_services {
        fail("setup_bridge_grants_evidence");
    }
    let value = decode_report(&record.report, route, context.format);
    let (status, reason) = match value.status() {
        status::admission_refused => ("admission_refused", "manifest_ceiling"),
        status::returned => ("returned", "none"),
        status::execution_refused if value.reason() == reason::service => {
            ("execution_refused", "service")
        }
        _ => ("execution_refused", "executor"),
    };
    #[cfg(feature = "native_renderer_desktop_test")]
    let report_limit = matches!(route, route::desktop);
    #[cfg(feature = "native_renderer_sidebar_test")]
    let report_limit = report_limit || route == route::sidebar;
    #[cfg(feature = "native_renderer_conversation_test")]
    let report_limit = report_limit || route.reads_conversation();
    #[cfg(feature = "native_renderer_desktop_test")]
    let reason = if report_limit && value.status() == status::execution_refused {
        anomalous_native_runtime::execution_report::reason::as_str(value.reason())
            .unwrap_or_else(|| fail("renderer_report_reason"))
    } else {
        reason
    };
    let seen = &record.completion;
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.scenario","level":"info","method":{method},"request_id":{id},"scenario":{index},"arena_base":{},"zeroed_bytes":{},"stack_touched_bytes":{},"calls":{},"timer_ticks":{},"invalid":{},"exits":{},"bootstrap_services":{},"console_attempts":{},"console_writes":{},"console_rejected":{},"console_bytes":{},"edition_attempts":{},"edition_reads":{},"edition_rejected":{},"edition_read_bytes":{},"edition_source_reads":{},"allocator_service_borrows":{},"allocator_nested_denials":{},"sector_attempts":{},"sector_read_mask":{},"sector_reads":{},"sector_writes":0,"sector_flushes":0,"sector_trace":{},"reply_attempts":{},"replies_staged":{},"reply_bytes":{},"rejected":{},"status":"{status}","reason":"{reason}","reason_code":{},"instructions":{},"line":{},"resources_restored":true,"authority_revoked":true,"source_released":true,"result":"#,
        selected.base,
        record.zeroed_bytes,
        record.stack_touched_bytes,
        record.calls,
        record.timer_ticks,
        record.invalid,
        record.exits,
        record.granted[2],
        record.console_attempts,
        record.console_writes,
        record.console_rejected,
        record.console_bytes,
        record.edition_attempts,
        record.edition_reads,
        record.edition_rejected,
        record.edition_read_bytes,
        record.edition_source_reads,
        record.allocator_service_borrows,
        record.allocator_nested_denials,
        seen.sector_attempts,
        seen.sector_read_mask,
        seen.sector_reads,
        seen.sector_trace,
        seen.reply_attempts,
        seen.staged(),
        seen.body_length,
        seen.rejected,
        value.reason(),
        value.instructions(),
        value.line(),
    );
    match value.result() {
        Some(result) => {
            let _ = write!(serial, "{result}");
        }
        None => {
            let _ = write!(serial, "null");
        }
    }
    let _ = write!(serial, r#","report_hex":""#);
    for byte in record.report {
        let _ = write!(serial, "{byte:02x}");
    }
    let _ = writeln!(serial, r#""}}"#);
}
