//! Boot a Ny vessel and let it speak the rite ABI.
//!
//! The vessel's code is not assembled into this kernel. It is a Ny object
//! compiled from `vessels/ny-vessel`, entered through `__ny_entry`,
//! linked against the freestanding runtime the Ny SDK ships, and carried here
//! by `cargo xtask ny-vessel-inspect` as an inspected payload. Nothing in that
//! object knows this ABI exists: the Anomalous-owned half of the vessel is the
//! only part that names a mailbox or an interrupt vector, which is what ADR
//! 0019 asks for while the rite ABI is unstable.
//!
//! The division is memory. This fixture installs a region, the vessel's Ny
//! half composes its message into it, and the vessel's Anomalous half reads
//! the message back out and submits it as one `console_write`, then exits with
//! what Ny returned. A Ny object publishes `__ny_entry` and nothing else, so
//! the region is the only channel it has, and it is enough.
//!
//! The traffic now runs both ways. Ny asks for a line through a
//! `session_input_read`, this fixture answers with one, and Ny composes a
//! third message around text it could not have contained and speaks that. The
//! region checks tell the two kinds of message apart: the composed ones are
//! found in the region, the quoted one is not there to find.
//!
//! What this proves is that a Ny vessel boots and completes rites under the
//! ordinary dispatcher, in both directions. It is not a general Ny runtime, a
//! loader for arbitrary objects, or a claim about any Ny feature the vessel
//! does not use. In particular the vessel's request asks to wait rather than
//! poll, but nothing here parks: this fixture is the only source of input and
//! its line is ready before the vessel asks. A rite that actually blocks needs
//! a second task, and that is a separate slice.
use anomalous_abi::{
    id_128, rite_call, rite_display_patch_v1, rite_operation, rite_payload_kind, rite_reply,
    rite_rights, rite_session_input_delivery_v1, rite_session_input_origin, rite_status,
};
use core::arch::asm;
use core::fmt::Write;
use core::mem;
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering, compiler_fence};

use super::address_space::{address_space, extent_permissions, mapping_evidence};
#[cfg(feature = "ny_vessel_test")]
use super::ny_launch_profile::profile;
#[cfg(feature = "ny_selectable_peer_test")]
use super::ny_launch_profile::{request, selection, session};
#[cfg(feature = "ny_selectable_peer_test")]
use super::ny_peer_plan::{image_error, input_length};
use super::ny_vessel_layout::{code_address, page_size, user_window_address, vessel_layout};
use super::ny_vessel_links::link_session;
use super::rite_transport::{
    call_size, clear_and_verify_bytes, copy_admitted_body, decode_display_patch,
    decode_exit_payload, decode_session_input_request, display_patch_pixels, link_reply_fits,
    prepare_session_input_delivery_reply, publish_link_reply, read_call, reply_size, rite_scratch,
    scratch_is_zero, session_input_delivery_size, session_input_request_size,
    transport_payload_limit, write_reply,
};
use super::{descriptors, paging};
use crate::act::{act_authority, actor, classified_rights, consequence};
use crate::circle::{circle_child_kind, circle_mapping_capacity, circle_table};
use crate::console::{screen_console, serial_port};
use crate::identity::{circle_id, fixture_principal_id, task_identity};
use crate::memory;
use crate::memory::physical::{
    frame_accounting, frame_allocator, frame_lease, frame_purpose, physical_range,
};
use crate::rite::{rite_admission, rite_channel, rite_decision};
use crate::task::{synthetic_origin_metadata, task_binding, task_bounds, task_state, task_table};

#[cfg(feature = "ny_console_loader_test")]
#[path = "ny_vessel_loader.rs"]
mod loader;

/// Two pages of code, mapped as one extent. One page held the vessel until it
/// gained a failure path, and the extent keeps the mapping count at the three
/// a circle admits rather than spending a second one on the pair.
const code_pages: u64 = 2;
const writable_address: u64 = user_window_address + 0x3000;
const arena_address: u64 = user_window_address + 0x4000;

#[cfg(feature = "ny_vessel_test")]
impl profile {
    const fn mailbox_offset(self) -> u64 {
        (self.writable_pages() - 1) * page_size
    }

    const fn mailbox_address(self) -> u64 {
        writable_address + self.mailbox_offset()
    }
}

#[cfg(feature = "ny_planned_peer_test")]
#[path = "ny_vessel_planner.rs"]
mod planner;

#[cfg(feature = "ny_filter_peer_test")]
use super::ny_peer_plan::filter::{self, frame as peer_input, text as peer_text};
#[cfg(not(feature = "ny_filter_peer_test"))]
type peer_text = u8;
#[cfg(not(feature = "ny_filter_peer_test"))]
type peer_input = peer_text;

fn peer_delivery(input: &peer_input, sequence: u8) -> Option<&peer_text> {
    #[cfg(feature = "ny_filter_peer_test")]
    {
        input.delivery(sequence)
    }
    #[cfg(not(feature = "ny_filter_peer_test"))]
    {
        (sequence == 1).then_some(input)
    }
}

fn peer_bytes(value: &peer_text) -> &[u8] {
    #[cfg(feature = "ny_filter_peer_test")]
    {
        value.as_bytes()
    }
    #[cfg(not(feature = "ny_filter_peer_test"))]
    {
        core::slice::from_ref(value)
    }
}

struct task_image<'a> {
    header: &'a vessel_header,
    #[cfg(feature = "ny_planned_peer_test")]
    source: planner::source<'a>,
}

impl<'a> task_image<'a> {
    fn native(header: &'a vessel_header) -> Self {
        Self {
            header,
            #[cfg(feature = "ny_planned_peer_test")]
            source: planner::source::native,
        }
    }

    fn image_permissions(&self) -> extent_permissions {
        // Ny and its planner both execute code on the second page. Only
        // the admitted Windows task uses it solely for read-only data.
        #[cfg(feature = "ny_planned_peer_test")]
        if matches!(self.source, planner::source::prepared(_)) {
            return extent_permissions::user_image { code_pages: 1 };
        }
        extent_permissions::uniform(paging::page_permissions {
            user: true,
            writable: false,
            executable: true,
        })
    }

    fn writable_pages(&self) -> u64 {
        #[cfg(feature = "ny_planned_peer_test")]
        if matches!(self.source, planner::source::planner { .. }) {
            return self.header.writable_pages() + planner::input_pages;
        }
        self.header.writable_pages()
    }

    fn payload_start(&self) -> *const u8 {
        #[cfg(feature = "ny_planned_peer_test")]
        if let planner::source::planner { code, .. } = self.source {
            return code.as_ptr();
        }
        self.header.profile.carrier().payload_start
    }
}

const rite_gate_vector: u64 = 0xf3;
const sanitized_flags: u64 = 0x2;
const cr0_task_switched: u64 = 1 << 3;
const status_completed: u64 = 0x40;

/// The host selects the guest code path and its authority independently.
#[derive(Clone, Copy, Eq, PartialEq)]
enum vessel_mode {
    /// A reviewed application chooses how many writes to make before exiting.
    console,
    speaking,
    failing,
    /// A separate launch with only a terminal exit. Its output is inert data.
    #[cfg(feature = "ny_planned_peer_test")]
    planning,
    /// The second task, entered at the image's own peer door while the vessel
    /// is parked at its yield. A serial peer receives its validated frame
    /// through session input rites in its own address space and mailbox.
    peering(Option<peer_input>),
    /// Same guest code and initial grant. The supervisor changes either
    /// attendance at launch or the send right after the port is live.
    linking,
    unattended,
    revoked,
    /// The run that draws. A rectangle and a colour through `display_update`,
    /// which is the whole point of the display stub: the kernel could paint
    /// before this run existed and nothing written in Ny could ask it to.
    ///
    /// It asks twice. The second rectangle has no area, so the stub refuses it
    /// without troubling the kernel, and Ny checks the refusal -- a vessel that
    /// cannot tell an impossible request from a stopped machine cannot do
    /// anything sensible about the first.
    drawing,
}

const speaking_phases: [gate_phase; 6] = [
    gate_phase::first_console_write,
    gate_phase::second_console_write,
    gate_phase::input_read(1),
    gate_phase::processor_yield,
    gate_phase::third_console_write,
    gate_phase::task_exit,
];
const failing_phases: [gate_phase; 2] = [gate_phase::failure_console_write, gate_phase::task_exit];
const peering_phases: [gate_phase; 2] = [gate_phase::peer_console_write(0), gate_phase::task_exit];
const serial_peer_phases: [gate_phase; 3] = [
    gate_phase::input_read(1),
    gate_phase::peer_console_write(1),
    gate_phase::task_exit,
];
#[cfg(feature = "ny_filter_peer_test")]
const two_delivery_phases: [gate_phase; 5] = [
    gate_phase::input_read(1),
    gate_phase::peer_console_write(1),
    gate_phase::input_read(2),
    gate_phase::peer_console_write(2),
    gate_phase::task_exit,
];
#[cfg(feature = "ny_selectable_peer_test")]
const three_delivery_phases: [gate_phase; 7] = [
    gate_phase::input_read(1),
    gate_phase::peer_console_write(1),
    gate_phase::input_read(2),
    gate_phase::peer_console_write(2),
    gate_phase::input_read(3),
    gate_phase::peer_console_write(3),
    gate_phase::task_exit,
];
const linking_phases: [gate_phase; 6] = [
    gate_phase::port_declare_refused,
    gate_phase::port_declare,
    gate_phase::endpoint_send,
    gate_phase::purpose_refused,
    gate_phase::endpoint_receive,
    gate_phase::task_exit,
];
const denied_send_phases: [gate_phase; 4] = [
    gate_phase::port_declare_refused,
    gate_phase::port_declare,
    gate_phase::send_refused,
    gate_phase::task_exit,
];
/// Draw, then exit. The refused second call is not a phase: the stub answers
/// it without reaching the gate, which is the point of refusing in the stub,
/// and a phase for it would assert that a rite happened when none did.
const drawing_phases: [gate_phase; 2] = [gate_phase::display_fill, gate_phase::task_exit];
/// The longest run, which is what the observation array has to hold.
const max_call_count: usize = if cfg!(feature = "ny_console_vessel_test") {
    crate::act::act_ledger_capacity
} else {
    #[cfg(feature = "ny_selectable_peer_test")]
    {
        three_delivery_phases.len()
    }
    #[cfg(not(feature = "ny_selectable_peer_test"))]
    {
        speaking_phases.len()
    }
};

impl vessel_mode {
    const fn is_filter_peer(&self) -> bool {
        #[cfg(feature = "ny_filter_peer_test")]
        if let Self::peering(Some(frame)) = self {
            return frame.is_filter();
        }
        false
    }

    const fn write_failed(&self) -> bool {
        #[cfg(feature = "ny_filter_peer_test")]
        if let Self::peering(Some(frame)) = self {
            return frame.write_failed();
        }
        false
    }

    const fn short_write(&self) -> Option<usize> {
        #[cfg(feature = "ny_filter_peer_test")]
        if let Self::peering(Some(frame)) = self {
            return frame.short_write();
        }
        None
    }

    /// Completed pairs whose evidence was checked and emitted at the gate.
    /// Only the live stream reuses its current read and write slots.
    const fn prior_input(&self) -> (usize, usize) {
        #[cfg(feature = "ny_selectable_peer_test")]
        if let Self::peering(Some(frame)) = self
            && let Some(history) = frame.stream_history()
        {
            return history;
        }
        (0, 0)
    }

    const fn cell_value(self) -> u64 {
        match self {
            #[cfg(feature = "ny_planned_peer_test")]
            Self::planning => 0,
            Self::console | Self::speaking => 0,
            Self::failing => 1,
            // Modes 1..=3 count deliveries before EOF. A failed second
            // read has its own private mode outside that range.
            #[cfg(feature = "ny_filter_peer_test")]
            Self::peering(Some(frame)) if frame.read_failed() => 4,
            #[cfg(feature = "ny_filter_peer_test")]
            Self::peering(Some(frame)) if frame.is_filter() => frame.delivery_count() as u64,
            Self::peering(_) => 0,
            Self::linking | Self::unattended | Self::revoked => 2,
            Self::drawing => 3,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            #[cfg(feature = "ny_planned_peer_test")]
            Self::planning => "planning",
            Self::console => "console",
            Self::speaking => "speaking",
            Self::failing => "failing",
            Self::peering(_) => "peering",
            Self::linking => "linking",
            Self::unattended => "unattended",
            Self::revoked => "revoked",
            Self::drawing => "drawing",
        }
    }

    const fn phases(self) -> &'static [gate_phase] {
        match self {
            #[cfg(feature = "ny_planned_peer_test")]
            Self::planning => &[gate_phase::task_exit],
            // Only the initial state is fixed. The inspected return site selects
            // each subsequent operation, including an immediate exit.
            Self::console => &[gate_phase::application_write],
            Self::speaking => &speaking_phases,
            Self::failing => &failing_phases,
            Self::peering(None) => &peering_phases,
            #[cfg(feature = "ny_selectable_peer_test")]
            Self::peering(Some(frame)) if frame.delivery_count() == 3 => &three_delivery_phases,
            #[cfg(feature = "ny_filter_peer_test")]
            Self::peering(Some(frame)) if frame.delivery_count() == 2 => &two_delivery_phases,
            Self::peering(Some(_)) => &serial_peer_phases,
            Self::linking => &linking_phases,
            Self::unattended | Self::revoked => &denied_send_phases,
            Self::drawing => &drawing_phases,
        }
    }

    /// Where this run is entered. The peer is the same image at a different
    /// door; everything else starts at the entry.
    const fn entry_is_peer_door(self) -> bool {
        matches!(self, Self::peering(_))
    }

    const fn grant(self) -> u64 {
        let operations = match self {
            #[cfg(feature = "ny_planned_peer_test")]
            Self::planning => 0,
            Self::speaking => {
                rite_rights::console_write
                    | rite_rights::session_input_read
                    | rite_rights::task_yield
            }
            Self::console | Self::failing | Self::peering(None) => rite_rights::console_write,
            Self::peering(Some(_)) => rite_rights::console_write | rite_rights::session_input_read,
            Self::drawing => rite_rights::display_update,
            Self::linking | Self::unattended | Self::revoked => {
                rite_rights::port_declare
                    | rite_rights::endpoint_send
                    | rite_rights::endpoint_receive
            }
        };
        operations | rite_rights::task_exit
    }

    const fn uses_links(self) -> bool {
        matches!(self, Self::linking | Self::unattended | Self::revoked)
    }

    fn authority(self) -> Result<act_authority, &'static str> {
        if !self.uses_links() {
            return Ok(act_authority::host());
        }
        // Model an outward send on a private loopback. Attendance is a
        // supervisor fixture input, never a field in the guest mailbox.
        let mut costs = [consequence::outward as u8; classified_rights];
        for right in [rite_rights::port_declare, rite_rights::task_exit] {
            costs[right.trailing_zeros() as usize] = consequence::arrangement as u8;
        }
        act_authority::try_new(
            actor::agent {
                attended: self != Self::unattended,
            },
            costs,
        )
        .map_err(|_| "ny_vessel_invalid_actor_policy")
    }

    // A streamed pair may be retired before this slot is reused. Console
    // observations have no retired prefix and can repeat the write phase.
    fn sequence_at(self, index: usize) -> Result<u64, &'static str> {
        u64::try_from(2 * self.prior_input().0 + index + 1)
            .map_err(|_| "ny_vessel_sequence_missing")
    }

    const fn call_count(self) -> usize {
        self.phases().len()
    }

    /// The key reader chooses a byte-sized status. A supervised I/O
    /// failure must reach the filter's own ExitProcess(1) path.
    fn accepts_exit(self, code: i32) -> bool {
        code == match self {
            #[cfg(feature = "ny_planned_peer_test")]
            Self::planning => return u8::try_from(code).is_ok(),
            Self::console => return true,
            Self::speaking => expected_exit_code,
            Self::failing => expected_failure_exit_code,
            Self::peering(None) => expected_peer_exit_code,
            #[cfg(feature = "ny_filter_peer_test")]
            Self::peering(Some(frame)) if frame.is_filter() => {
                i32::from(frame.read_failed() || frame.write_failed())
            }
            Self::peering(Some(_)) => return u8::try_from(code).is_ok(),
            Self::linking => expected_linking_exit_code,
            Self::unattended | Self::revoked => 22,
            Self::drawing => expected_drawing_exit_code,
        }
    }
}

const link_message: &[u8; 5] = b"hello";
const declaration_size: usize = mem::size_of::<anomalous_abi::rite_port_declaration_v1>();
const send_size: usize = mem::size_of::<anomalous_abi::rite_bonded_value_v1>() + link_message.len();
const request_size: usize = mem::size_of::<anomalous_abi::rite_purposed_request_v1>();

/// What the vessel composes and sends. The vessel writes three times: once
/// with the message it composed, once to say it saw the first rite commit what
/// it sent -- which it only does if the count the rite returned matched, so
/// the second write is the vessel acting on the ABI rather than crossing it
/// again -- and once with an answer built around the line this fixture
/// delivered. All three are asserted here, so a change in what Ny produces
/// fails rather than being reported as whatever arrived.
const expected_first_text: &[u8] = b"Anomalous vessel speaks through a rite";
const expected_second_text: &[u8] = b"ny saw the rite succeed";
const expected_third_text: &[u8] = b"ny heard: say it back";
/// The line this fixture puts into the vessel's hands, and the words Ny wraps
/// around it. Ny cannot have contained the line, so finding it inside the
/// third message is the evidence that the delivery reached Ny's own code.
const expected_delivered_text: &[u8] = b"say it back";
const input_preface: &[u8] = b"ny heard: ";
/// The fixture keeps a copy of the last message each run committed. For the
/// fixed fixtures the largest it may hold is not one of the vessel's own: it
/// is the runtime's failure message, bounded by the cell the binding copies
/// that into. An application may supply up to 511 bytes in one console rite.
const console_capacity: usize = if cfg!(feature = "ny_console_vessel_test") {
    511
} else {
    failure_message_capacity
};
const expected_exit_code: i32 = 42;
/// What the binding exits with when Ny fails inside it. Stated in
/// `vessels/ny-vessel/entry.S`, and deliberately outside the range
/// of values Ny itself returns.
const expected_failure_exit_code: i32 = 70;
/// What the peer exits with. Stated in the binding beside the other two, and
/// outside the range of both so a transcript cannot confuse the three exits.
const expected_peer_exit_code: i32 = 55;
/// The Ny branch returns 43 only after checking the recovered bytes.
const expected_linking_exit_code: i32 = 43;
/// What the drawing run exits with. Ny has two early returns below it, 30 for
/// a fill that drew the wrong number of bytes and 31 for an impossible
/// rectangle that was not refused, so a failure says which half broke.
const expected_drawing_exit_code: i32 = 44;
/// What the peer says. It is a constant in the image, so it is quoted rather
/// than composed and never touches a region.
const expected_peer_text: &[u8] = b"a peer task spoke while ny waited";
/// The runtime's own failure message is not pinned by its bytes: it is English
/// prose owned upstream, and this fixture is not where its wording is decided.
/// What is required of it is that it is printable, that it fits the cell the
/// binding copies it into, and that it names the thing that went wrong.
const failure_message_mark: &[u8] = b"allocation failed";
const failure_message_capacity: usize = 256;
/// The first two allocations of the failing run, which is what the region
/// should hold afterwards: proof that it was exhausted by Ny concatenating
/// rather than by anything else.
const expected_exhausted_region_prefix: &[u8] = b"01234567890123456789";
const console_trace_word: u64 = 0x4e59_5645_5353_4c31;
/// Trace words shared with the three assembly submission sites.
const declare_trace_word: u64 = 0x4c49_4e4b_4445_4331;
const send_trace_word: u64 = 0x4c49_4e4b_5345_4e31;
const receive_trace_word: u64 = 0x4c49_4e4b_5245_4331;
/// "NYVESSL5", the display stub's trace.
const fill_trace_word: u64 = 0x4e59_5645_5353_4c35;
/// What the drawing run paints, and where. Small on purpose: one patch is the
/// unit the rite takes, and a run needing several would be testing the cutting,
/// which `oculus.lattice.painting` already proves pixel by pixel.
const fill_x: u32 = 4;
const fill_y: u32 = 7;
const fill_width: u32 = 16;
const fill_height: u32 = 3;
const fill_colour: u32 = 0x0033_66cc;
/// Three bytes a pixel, which is the figure Ny checks the rite's answer
/// against. Stated from the rectangle here too, so the two sides agree by
/// construction rather than by a number copied between them.
const fill_body_bytes: usize = (fill_width * fill_height * 3) as usize;
const exit_trace_word: u64 = 0x4e59_5645_5353_4c32;
const input_trace_word: u64 = 0x4e59_5645_5353_4c33;
const yield_trace_word: u64 = 0x4e59_5645_5353_4c34;

/// The payload header the build stage writes ahead of the image.
const header_words: usize = 14;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum gate_phase {
    first_console_write,
    second_console_write,
    /// The one-based delivery sequence distinguishes repeated reads.
    input_read(u8),
    /// Ny gives up the processor in the middle of its own work. Its address
    /// space is deactivated and reactivated around this rite, so what it
    /// holds has to survive the round trip.
    processor_yield,
    third_console_write,
    /// The only rite of the failing run before its exit: the runtime's failure
    /// message, spoken through the same stub the other writes use.
    failure_console_write,
    /// The matching delivery sequence, or zero for the peer without input.
    peer_console_write(u8),
    /// One complete application message. The sequence counts calls, not phases.
    application_write,
    /// Link 1, asked for too quietly and refused.
    ///
    /// The kernel refuses this, not the fixture and not the stub. What makes
    /// it worth a phase is that the vessel must be able to tell a refusal from
    /// a success and carry on, which is the difference between a program that
    /// has a permission model and one that merely has permissions.
    port_declare_refused,
    /// Link 1, within what the program was admitted to offer.
    port_declare,
    /// Link 3, carrying the classification the port declared.
    ///
    /// The label that crosses is the port's, never the sender's claim about
    /// it, and there is nowhere in this payload for the program to write one.
    endpoint_send,
    send_refused,
    purpose_refused,
    endpoint_receive,
    /// The one rite of the drawing run: a rectangle and a colour.
    display_fill,
    task_exit,
    idle,
}

impl gate_phase {
    const fn expected_status(self, mode: &vessel_mode) -> rite_status {
        match self {
            Self::peer_console_write(2) if mode.write_failed() => rite_status::interrupted,
            Self::port_declare_refused | Self::send_refused | Self::purpose_refused => {
                rite_status::denied
            }
            _ => rite_status::ok,
        }
    }

    /// Where this phase sits in the run it belongs to. The chain is the run's
    /// own list of phases, so the order, the length and the rite sequence are
    /// one statement per run rather than three matches that could disagree.
    fn index(self, mode: vessel_mode) -> Option<usize> {
        mode.phases().iter().position(|phase| *phase == self)
    }

    fn next(self, mode: vessel_mode) -> Option<Self> {
        let index = self.index(mode)?;
        Some(match mode.phases().get(index + 1) {
            Some(phase) => *phase,
            None => Self::idle,
        })
    }

    fn sequence(self, mode: vessel_mode) -> Option<u64> {
        self.index(mode)
            .and_then(|index| mode.sequence_at(index).ok())
    }

    const fn trace_word(self) -> Option<u64> {
        match self {
            // All three writes come from the same stub, so they carry the same
            // trace; the sequence the kernel assigns distinguishes them.
            Self::first_console_write
            | Self::second_console_write
            | Self::third_console_write
            | Self::failure_console_write
            | Self::peer_console_write(_)
            | Self::application_write => Some(console_trace_word),
            Self::input_read(_) => Some(input_trace_word),
            Self::processor_yield => Some(yield_trace_word),
            Self::task_exit => Some(exit_trace_word),
            // Both declarations carry the same trace, as the console writes
            // do; the kernel's sequence tells the refused one from the
            // honest one.
            Self::port_declare_refused | Self::port_declare => Some(declare_trace_word),
            Self::endpoint_send | Self::send_refused => Some(send_trace_word),
            Self::purpose_refused | Self::endpoint_receive => Some(receive_trace_word),
            Self::display_fill => Some(fill_trace_word),
            Self::idle => None,
        }
    }

    const fn operation(self) -> Option<rite_operation> {
        match self {
            Self::first_console_write
            | Self::second_console_write
            | Self::third_console_write
            | Self::failure_console_write
            | Self::peer_console_write(_)
            | Self::application_write => Some(rite_operation::console_write),
            Self::input_read(_) => Some(rite_operation::session_input_read),
            Self::processor_yield => Some(rite_operation::task_yield),
            Self::task_exit => Some(rite_operation::task_exit),
            Self::port_declare_refused | Self::port_declare => Some(rite_operation::port_declare),
            Self::endpoint_send | Self::send_refused => Some(rite_operation::endpoint_send),
            Self::purpose_refused | Self::endpoint_receive => {
                Some(rite_operation::endpoint_receive)
            }
            Self::display_fill => Some(rite_operation::display_update),
            Self::idle => None,
        }
    }

    /// Whether the bytes this phase carries were built in the region. A
    /// concatenation allocates; a literal is quoted straight out of the
    /// vessel's own image and never touches the region at all, and the failure
    /// message is copied into the vessel's state cell because by then the
    /// region is exactly what could not be allocated from. The fixture checks
    /// the region for these answers rather than taking them on trust.
    const fn composed_in_region(self) -> bool {
        matches!(self, Self::first_console_write | Self::third_console_write)
    }

    /// Whether the bytes this phase carries came from a delivery. Only the
    /// third write can say so: its text is the line this fixture handed over.
    const fn carries_delivery(self) -> bool {
        matches!(self, Self::third_console_write)
    }

    /// The bytes this phase must carry. The filter uses the input as a
    /// length reference. The read and exit carry no console text, and the
    /// runtime's failure message is checked by shape instead.
    fn text(self, mode: &vessel_mode) -> Option<&[u8]> {
        match self {
            Self::first_console_write => Some(expected_first_text),
            Self::second_console_write => Some(expected_second_text),
            Self::third_console_write => Some(expected_third_text),
            Self::peer_console_write(sequence) => match mode {
                vessel_mode::peering(Some(input)) => peer_delivery(input, sequence).map(peer_bytes),
                vessel_mode::peering(None) if sequence == 0 => Some(expected_peer_text),
                _ => None,
            },
                Self::application_write
                | Self::failure_console_write
                | Self::input_read(_)
            | Self::processor_yield
            | Self::task_exit
            // The link payloads are declarations and bonded values, not
            // console text; what crosses in them is checked by shape.
            | Self::port_declare_refused
            | Self::port_declare
            | Self::endpoint_send
            | Self::send_refused
            | Self::purpose_refused
            | Self::endpoint_receive
            // A patch is a rectangle and its pixels, checked by shape where
            // the body is decoded.
            | Self::display_fill
            | Self::idle => None,
        }
    }

    fn accepts_text(self, mode: &vessel_mode, expected: &[u8], actual: &[u8]) -> bool {
        if matches!(self, Self::peer_console_write(_)) && mode.is_filter_peer() {
            return actual.len() == expected.len()
                && actual.iter().all(|b| (b' '..=b'~').contains(b));
        }
        actual == expected
    }
}

fn phase_from_index(mode: vessel_mode, index: usize) -> Option<gate_phase> {
    mode.phases().get(index).copied()
}

/// Where the vessel's own code expects to resume after each submission. The
/// build stage states these, because a toolchain-produced image cannot be
/// described by this kernel's linker symbols.
#[derive(Clone, Copy)]
struct vessel_header {
    // Chosen by the supervisor, never decoded from the header words.
    profile: profile,
    /// The map the image's magic names, which only the image can state.
    layout: vessel_layout,
    image_length: u64,
    entry: u64,
    /// The door the second task is entered at, in the same code extent.
    peer_entry: u64,
    console_return: u64,
    input_return: u64,
    yield_return: u64,
    exit_return: u64,
    failed: u64,
    /// The cell in the vessel's own state page that this kernel writes before
    /// entry to choose the run. The only header address that is not code, so
    /// it is bounded against the writable profile instead.
    mode_cell: u64,
    /// Where the display stub resumes. Appended after the mode cell rather
    /// than placed beside the other returns, because the words are read by
    /// index: inserting one in the middle would have reinterpreted every field
    /// after it, and that builds cleanly and boots into nonsense.
    fill_return: u64,
    declare_return: u64,
    send_return: u64,
    receive_return: u64,
}

impl vessel_header {
    /// Who decides the writable extent differs by what is being launched. A
    /// launch profile is chosen before the image arrives and can name the
    /// filter's extra arena page; the image's own magic names a map the
    /// profile cannot know about, such as the loader's large one. Where a
    /// profile was chosen it decides, because only it distinguishes the
    /// filter; otherwise the image does. For the compact map both agree, and
    /// the static assertions hold them to that.
    const fn writable_pages(&self) -> u64 {
        if cfg!(any(
            feature = "ny_selectable_peer_test",
            feature = "ny_filter_peer_test"
        )) {
            self.profile.writable_pages()
        } else {
            self.layout.writable_pages()
        }
    }

    const fn mailbox_address(&self) -> u64 {
        self.layout.writable_address() + (self.writable_pages() - 1) * page_size
    }
}

#[derive(Clone, Copy)]
struct vessel_observation {
    grant: u64,
    remaining: u64,
    sequence: u64,
    status: rite_status,
    depth: usize,
    purpose: u32,
    bytes: u32,
    /// The validated write body. Only an ok reply commits these bytes.
    peer_output: Option<peer_text>,
}

impl vessel_observation {
    const fn empty() -> Self {
        Self {
            grant: 0,
            remaining: 0,
            sequence: 0,
            status: rite_status::faulted,
            depth: 0,
            purpose: 0,
            bytes: 0,
            peer_output: None,
        }
    }
}

#[cfg(feature = "ny_console_fp_loader_test")]
type console_cpu = super::application_cpu::cpu_session_group<1>;

struct vessel_context {
    // The published context stays on the resident supervisor stack until
    // the gate has restored the bootstrap CPU and wiped all three images.
    #[cfg(feature = "ny_console_fp_loader_test")]
    cpu: console_cpu,
    circles: circle_table,
    tasks: task_table,
    channel: Option<rite_channel>,
    /// Only run_once owns this launch's storage. A peer cannot inherit it.
    links: *mut link_session,
    admitted_root: u64,
    /// The one console both tasks commit through. `run_once` owns it for the
    /// whole run and each context points at it, because a second task has to
    /// commit its bytes the same way the vessel does and `screen_console` is
    /// handed in by boot rather than constructed here. Only one task runs at a
    /// time and the gate serializes every commit, so the aliasing is exactly
    /// as wide as the dispatch that uses it.
    screen: *mut screen_console,
    current_task: Option<task_identity>,
    phase: gate_phase,
    header: vessel_header,
    mailbox_alias: u64,
    active_root: u64,
    transition_stack_top: u64,
    scratch: rite_scratch,
    console_copy: [u8; console_capacity],
    /// Whether every pixel of the drawing run's patch carried the colour Ny
    /// asked for. Checked where the body is decoded, because that is the only
    /// place the bytes exist: the fixture presents no surface, so a patch that
    /// arrived intact and a patch that was drawn are different claims and only
    /// the first is made here.
    fill_pixels_matched: bool,
    console_copy_length: usize,
    mode: vessel_mode,
    observations: [vessel_observation; max_call_count],
    observation_count: usize,
    deliveries_published: usize,
    /// The runtime's failure message, as it arrived: its length, and whether
    /// it named the thing that went wrong. Its bytes are not pinned.
    failure_message_length: usize,
    failure_message_recognised: bool,
    /// The root this fixture returns to while the vessel is parked, and how
    /// many times the vessel's own root has been left and resumed.
    kernel_root: u64,
    address_space_round_trips: usize,
    /// The second task to enter while this one is parked, prepared before the
    /// vessel was entered because only the outer scope holds the allocator.
    /// Null on the runs that have no peer.
    peer: *mut peer_handoff,
    peer_ran: bool,
    body_copy_count: usize,
    body_bytes_copied: usize,
    reply_copy_count: usize,
    console_bytes_committed: usize,
    exit_code: Option<i32>,
    terminal_reply_copied: bool,
}

/// Everything a second task needs, held where the parked vessel's dispatch
/// can reach it. Its context is an ordinary `vessel_context` in the peering
/// mode, so the dispatcher, the validators and the reporting all work on it
/// unchanged -- a second task is a third run of the same machinery, not a
/// second machine.
struct peer_handoff {
    context: vessel_context,
    space: task_space,
    task: task_identity,
    circle: circle_id,
    /// The peer's own privilege-transition stack. The vessel is parked in the
    /// gate with its frame on the stack selected until the hand-off, so the
    /// peer cannot be allowed to push onto that one.
    privilege_stack: frame_lease,
    privilege_stack_top: u64,
}

struct task_delivery<'a> {
    rx: &'a [u8],
    #[cfg(feature = "ny_console_loader_test")]
    input: Option<&'a [u8]>,
}

struct task_space {
    profile: profile,
    layout: vessel_layout,
    #[cfg(feature = "ny_console_loader_test")]
    input_length: Option<usize>,
    #[cfg(feature = "ny_console_loader_test")]
    output: Option<loader::output_binding>,
    root: address_space,
    code_page: u64,
    writable_base: u64,
    stack_page: u64,
    stack_address: u64,
    payload_length: usize,
}

impl task_space {
    /// Who decides the writable extent differs by what is being launched, the
    /// same way it does for the header: a launch profile chosen before the
    /// image arrives, or the map the image's own magic names. Only the profile
    /// distinguishes the filter, so where one was chosen it decides.
    const fn writable_pages(&self) -> u64 {
        if cfg!(any(
            feature = "ny_selectable_peer_test",
            feature = "ny_filter_peer_test"
        )) {
            self.profile.writable_pages()
        } else {
            self.layout.writable_pages()
        }
    }

    /// The length of any post-boot delivery this space was prepared with.
    /// Answered here so a caller need not know whether the field is compiled.
    const fn delivered_input_length(&self) -> Option<usize> {
        #[cfg(feature = "ny_console_loader_test")]
        {
            self.input_length
        }
        #[cfg(not(feature = "ny_console_loader_test"))]
        {
            None
        }
    }

    /// The mailbox follows state and arena, before any optional input.
    const fn mailbox_alias(&self) -> u64 {
        self.writable_base + (self.writable_pages() - 1) * page_size
    }

    const fn arena_alias(&self) -> u64 {
        self.writable_base + self.layout.state_pages * page_size
    }
}

#[derive(Clone, Copy)]
#[repr(C)]
struct rite_gate_frame {
    accumulator: u64,
    base: u64,
    counter: u64,
    data: u64,
    frame_pointer: u64,
    source_index: u64,
    destination_index: u64,
    register_8: u64,
    register_9: u64,
    register_10: u64,
    register_11: u64,
    register_12: u64,
    register_13: u64,
    register_14: u64,
    register_15: u64,
    vector: u64,
    error_code: u64,
    instruction_pointer: u64,
    code_segment: u64,
    flags: u64,
    stack_pointer: u64,
    stack_segment: u64,
}

const _: () = {
    assert!(code_address == user_window_address + page_size);
    assert!(writable_address == code_address + code_pages * page_size);
    assert!(call_size == 40);
    assert!(reply_size == 40);
    assert!(mem::size_of::<rite_gate_frame>() == 22 * mem::size_of::<u64>());
    assert!(arena_address == writable_address + page_size);
    assert!(vessel_layout::compact.writable_address() == user_window_address + 0x3000);
    assert!(vessel_layout::compact.mailbox_address() == user_window_address + 0x5000);
    assert!(profile::standard.mailbox_address() == user_window_address + 0x5000);
    assert!(profile::filter.mailbox_address() == user_window_address + 0x6000);
    assert!(expected_first_text.len() < transport_payload_limit as usize);
    assert!(expected_second_text.len() <= console_capacity);
    assert!(expected_third_text.len() <= console_capacity);
    assert!(failure_message_capacity <= console_capacity);
    assert!(failure_message_mark.len() <= failure_message_capacity);
    #[cfg(feature = "ny_filter_peer_test")]
    assert!(two_delivery_phases.len() <= max_call_count);
    assert!(session_input_request_size == 16);
    assert!(session_input_delivery_size == 280);
};

/// The third message is the preface and the delivered line, in that order.
/// Stating it as one literal keeps the transcript readable; tying it to its
/// two halves here keeps it honest, so a delivery changed without changing
/// what the vessel is expected to say fails to compile.
const _: () = {
    assert!(expected_third_text.len() == input_preface.len() + expected_delivered_text.len());
    let mut index = 0;
    while index < input_preface.len() {
        assert!(expected_third_text[index] == input_preface[index]);
        index += 1;
    }
    while index < expected_third_text.len() {
        assert!(expected_third_text[index] == expected_delivered_text[index - input_preface.len()]);
        index += 1;
    }
};

static active_context: AtomicPtr<vessel_context> = AtomicPtr::new(ptr::null_mut());
static gate_active: AtomicBool = AtomicBool::new(false);
static mut saved_kernel_stack: u64 = 0;
static mut saved_task_switched: u64 = 0;

unsafe extern "C" {
    fn x86_64_enter_ny_vessel_task(
        instruction_pointer: u64,
        stack_pointer: u64,
        data_selector: u64,
        code_selector: u64,
        saved_stack: *mut u64,
    ) -> u64;
    fn x86_64_resume_ny_vessel_task(
        status: u64,
        saved_stack: u64,
        original_task_switched: u64,
    ) -> !;

    static x86_64_ny_vessel_header_start: u8;
    static x86_64_ny_vessel_header_end: u8;
    static x86_64_ny_vessel_payload_start: u8;
    static x86_64_ny_vessel_payload_end: u8;
}

#[cfg(feature = "ny_selectable_peer_test")]
unsafe extern "C" {
    static x86_64_ny_key_header_start: u8;
    static x86_64_ny_key_header_end: u8;
    static x86_64_ny_key_payload_start: u8;
    static x86_64_ny_key_payload_end: u8;
    static x86_64_ny_key_code_start: u8;
    static x86_64_ny_key_code_end: u8;
    static x86_64_ny_key_digest: u8;
    static x86_64_ny_key_exit: u8;
}

// This is the sole association between a profile and its linked artifacts.
// A selection never supplies a pointer, length, binding or digest.
struct vessel_carrier {
    header_start: *const u8,
    header_end: *const u8,
    payload_start: *const u8,
    payload_end: *const u8,
    #[cfg(feature = "ny_planned_peer_test")]
    plan: planner::carrier,
}

impl profile {
    fn carrier(self) -> vessel_carrier {
        #[cfg(feature = "ny_selectable_peer_test")]
        if self == Self::standard {
            return vessel_carrier {
                header_start: ptr::addr_of!(x86_64_ny_key_header_start),
                header_end: ptr::addr_of!(x86_64_ny_key_header_end),
                payload_start: ptr::addr_of!(x86_64_ny_key_payload_start),
                payload_end: ptr::addr_of!(x86_64_ny_key_payload_end),
                plan: planner::carrier {
                    start: ptr::addr_of!(x86_64_ny_key_code_start),
                    end: ptr::addr_of!(x86_64_ny_key_code_end),
                    digest: ptr::addr_of!(x86_64_ny_key_digest),
                    exit: ptr::addr_of!(x86_64_ny_key_exit),
                },
            };
        }
        vessel_carrier {
            header_start: ptr::addr_of!(x86_64_ny_vessel_header_start),
            header_end: ptr::addr_of!(x86_64_ny_vessel_header_end),
            payload_start: ptr::addr_of!(x86_64_ny_vessel_payload_start),
            payload_end: ptr::addr_of!(x86_64_ny_vessel_payload_end),
            #[cfg(feature = "ny_planned_peer_test")]
            plan: planner::carrier::primary(),
        }
    }
}

#[cfg(feature = "ny_selectable_peer_test")]
fn select_profile(serial: &mut serial_port, phase: selection) -> Result<request, &'static str> {
    match phase {
        selection::first => writeln!(serial, r#"{{"schema":1,"event":"kernel.ny_vessel.select","level":"info","protocol":"NYS1","profiles":2}}"#),
        selection::next | selection::retry => {
            if !serial.receive_idle() {
                return Err("ny_plan_selection_early");
            }
            if phase == selection::retry {
                writeln!(serial, r#"{{"schema":1,"event":"kernel.ny_vessel.retry","level":"info","protocol":"NYN1","attempt":2}}"#)
            } else {
                writeln!(serial, r#"{{"schema":1,"event":"kernel.ny_vessel.next","level":"info","protocol":"NYN1","launch":2}}"#)
            }
        }
    }
    .map_err(|_| "ny_plan_report_failed")?;
    let choice = phase.receive(|frame| {
        serial
            .receive_bounded(frame, peer_polls)
            .map_err(|_| "ny_plan_selection_failed")
    })?;
    writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.ny_vessel.selected","level":"info","profile":"{}"}}"#,
        choice.profile.label()
    )
    .map_err(|_| "ny_plan_report_failed")?;
    Ok(choice)
}

pub(super) fn run(mut screen: screen_console) -> ! {
    screen.initialize();
    let kernel_cr3 = paging::read_cr3();
    let result = memory::with_frame_allocator(move |allocator| {
        run_with_allocator(allocator, kernel_cr3, screen)
    });

    if paging::read_cr3() != kernel_cr3 {
        // SAFETY: This is the exact root captured before the bounded proof, and
        // every feature-owned root borrows its still-live supervisor branch.
        unsafe { paging::write_cr3(kernel_cr3) };
    }
    if paging::read_cr3() != kernel_cr3 {
        fail("kernel_root_restore_failed");
    }
    let run_counts {
        peers,
        deliveries,
        interrupted_writes,
    } = match result {
        Ok(Ok(count)) => count,
        Ok(Err(reason)) => fail(reason),
        Err(error) => fail(error.reason()),
    };

    let mut serial = serial_port::com1();
    serial.initialize();
    if cfg!(feature = "ny_console_vessel_test") {
        let event = if cfg!(feature = "ny_console_loader_test") {
            "kernel.console_loader.passed"
        } else {
            "kernel.console_vessel.passed"
        };
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"{event}","level":"info","terminal":true}}"#
        );
        super::qemu_exit_success();
        super::halt_forever()
    }
    // The five non-speaking runs contribute 18 calls, 12 commits and
    // one write. Each speaking run adds six calls plus its peer's reads,
    // writes and exit. The native peer only writes and exits.
    // An interrupted write was a settled call but never reached the screen.
    let writes = deliveries.max(peers);
    let calls = (speaking_phases.len() + 1) * peers + deliveries + writes;
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":{},"peer_tasks":{},"calls":{},"commits":{},"denials":6,"revocations":1,"link_deliveries":1,"console_writes":{},"deliveries":{},"yields":{},"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true}}"#,
        5 + peers,
        peers,
        18 + calls,
        12 + calls - interrupted_writes,
        1 + 3 * peers + writes - interrupted_writes,
        peers + deliveries,
        peers
    );
    super::qemu_exit_success();
    super::halt_forever()
}

#[derive(Default)]
struct run_counts {
    peers: usize,
    deliveries: usize,
    interrupted_writes: usize,
}

impl run_counts {
    fn include(&mut self, run: Self) {
        self.peers += run.peers;
        self.deliveries += run.deliveries;
        self.interrupted_writes += run.interrupted_writes;
    }
}

fn ready_for_launch(kernel_cr3: u64) -> bool {
    active_context.load(Ordering::Acquire).is_null()
        && !gate_active.load(Ordering::Acquire)
        && paging::read_cr3() == kernel_cr3
        && paging::protections_are_enabled()
        && maskable_interrupts_are_disabled()
}

fn announce_launch(
    serial: &mut serial_port,
    profile: profile,
) -> Result<vessel_header, &'static str> {
    let header = read_header(profile)?;
    writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.ny_vessel.ready","level":"info","arch":"x86_64","vector":243,"grant":{},"image_bytes":{},"entry":{},"region_pages":1,"operations":3}}"#,
        vessel_mode::speaking.grant(),
        header.image_length,
        header.entry
    ).map_err(|_| "ny_plan_report_failed")?;

    Ok(header)
}

// A console-only build returns from the console launch below, which makes the
// peer sequence after it genuinely dead in that configuration rather than
// merely unreached. Every other build runs the sequence and never the console
// launch, so neither path can be removed.
#[cfg_attr(
    all(
        feature = "ny_console_vessel_test",
        not(feature = "ny_selectable_peer_test")
    ),
    allow(unreachable_code)
)]
fn run_with_allocator(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    screen: screen_console,
) -> Result<run_counts, &'static str> {
    if !ready_for_launch(kernel_cr3) {
        return Err("initial_ny_vessel_state_invalid");
    }
    let initial = allocator.accounting();
    if initial.free == 0
        || initial.data_owned != 0
        || initial.table_owned != 0
        || initial.active_leases != 0
        || initial.bound_leases != 0
    {
        return Err("initial_accounting_invalid");
    }

    let mut serial = serial_port::com1();
    serial.initialize();
    if cfg!(feature = "ny_console_vessel_test") && cfg!(feature = "ny_serial_peer_test") {
        return Err("console_vessel_profile_invalid");
    }
    #[cfg(feature = "ny_console_loader_test")]
    if !cfg!(feature = "ny_serial_peer_test") {
        loader::run(allocator, kernel_cr3, screen, &mut serial, initial)?;
        return Ok(run_counts::default());
    }
    #[cfg(feature = "ny_selectable_peer_test")]
    let opening = select_profile(&mut serial, selection::first)?;
    #[cfg(feature = "ny_selectable_peer_test")]
    let profile = opening.profile;
    #[cfg(not(feature = "ny_selectable_peer_test"))]
    let profile = if cfg!(feature = "ny_filter_peer_test") {
        profile::filter
    } else {
        profile::standard
    };
    // The console vessel runs one launch and reports its own receipt.
    // Gated rather than branched at run time because the selectable
    // sequence gives run_once an argument this call cannot supply.
    #[cfg(all(
        feature = "ny_console_vessel_test",
        not(feature = "ny_selectable_peer_test")
    ))]
    {
        let mut header = read_header(profile)?;
        console_ready(&mut serial, &header)?;
        run_once(
            allocator,
            kernel_cr3,
            &mut header,
            vessel_mode::console,
            screen,
            &mut serial,
            initial,
            None,
        )?;
        return Ok(run_counts::default());
    }
    let mut screen = screen;
    let mut counts = run_counts::default();
    let mut header = announce_launch(&mut serial, profile)?;
    // A pair adds exactly one speaking run. Nothing from its request
    // determines which carrier, file or input the next peer will use.
    #[cfg(feature = "ny_selectable_peer_test")]
    if matches!(opening.mode, session::pair | session::failover) {
        let (next_screen, run) = run_once(
            allocator,
            kernel_cr3,
            &mut header,
            opening.mode,
            vessel_mode::speaking,
            screen,
            &mut serial,
            initial,
            None,
        )?;
        screen = next_screen;
        counts.include(run);
        // run_once already withdrew both grants, wiped the task spaces
        // and checked the final input outcome, including late refusals.
        if allocator.accounting() != initial || !ready_for_launch(kernel_cr3) {
            return Err("ny_vessel_handoff_state_invalid");
        }
        let next = select_profile(&mut serial, selection::next)?;
        header = announce_launch(&mut serial, next.profile)?;
    }

    #[cfg(feature = "ny_selectable_peer_test")]
    let final_launch = match opening.mode {
        session::recover | session::stream => opening.mode,
        _ => session::single,
    };
    // Fresh state, mappings and channel on every launch, including the
    // three runs that execute exactly the same Ny linking branch.
    for mode in [
        vessel_mode::speaking,
        vessel_mode::failing,
        vessel_mode::drawing,
        vessel_mode::linking,
        vessel_mode::unattended,
        vessel_mode::revoked,
    ] {
        let (next_screen, run) = run_once(
            allocator,
            kernel_cr3,
            &mut header,
            #[cfg(feature = "ny_selectable_peer_test")]
            final_launch,
            mode,
            screen,
            &mut serial,
            initial,
            None,
        )?;
        screen = next_screen;
        counts.include(run);
    }
    Ok(counts)
}

#[cfg(feature = "ny_console_vessel_test")]
fn console_ready(serial: &mut serial_port, header: &vessel_header) -> Result<(), &'static str> {
    if header.console_return == header.exit_return {
        return Err("console_vessel_profile_invalid");
    }
    // A small image can use any map. Keep the original compact receipt.
    let layout = match header.layout {
        vessel_layout::compact => "",
        #[cfg(feature = "ny_console_loader_test")]
        vessel_layout::large => r#","layout":"large""#,
        #[cfg(feature = "ny_console_loader_test")]
        vessel_layout::expanded => r#","layout":"expanded""#,
        _ => return Err("console_vessel_layout_invalid"),
    };
    writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.console_vessel.ready","level":"info","arch":"x86_64","vector":243,"grant":{},"image_bytes":{},"entry":{},"max_writes":{},"max_bytes":{}{layout}}}"#,
            vessel_mode::console.grant(), header.image_length, header.entry, max_call_count - 1, console_capacity
        ).map_err(|_| "console_vessel_report_failed")
}

/// Return the console and the checked counts for this run's peer, if any.
#[allow(clippy::too_many_arguments)]
fn run_once(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    header: &mut vessel_header,
    #[cfg(feature = "ny_selectable_peer_test")] launch: session,
    mode: vessel_mode,
    screen: screen_console,
    serial: &mut serial_port,
    initial: frame_accounting,
    prepared: Option<task_space>,
) -> Result<(screen_console, run_counts), &'static str> {
    let mut screen = screen;
    // Both contexts point at this one console. Naming the slot separately
    // keeps the console itself nameable, so it goes back to the caller by
    // value at the end rather than being read out through the pointer.
    let screen_slot = ptr::from_mut(&mut screen);
    // The run that yields is the one that has somewhere to yield to. Prepared
    // before the vessel is entered, because the dispatch that hands over does
    // not hold the allocator and must find the second task already standing.
    let mut peer = if mode == vessel_mode::speaking {
        #[cfg(feature = "ny_planned_peer_test")]
        let peer = {
            let attempt = planner::receive_peer(
                allocator,
                kernel_cr3,
                header,
                screen_slot,
                serial,
                #[cfg(feature = "ny_selectable_peer_test")]
                launch,
            );
            // Only a clean refusal before application admission may spend
            // the one retry. The second call returns directly to the normal
            // path, so neither a second refusal nor a later fault can retry.
            #[cfg(feature = "ny_selectable_peer_test")]
            let attempt = match attempt {
                Err(error @ image_error::refused(_)) if launch == session::recover => {
                    let restored = allocator.accounting();
                    if restored != initial || !ready_for_launch(kernel_cr3) {
                        return Err("ny_vessel_rollback_state_invalid");
                    }
                    writeln!(
                        serial,
                        r#"{{"schema":1,"event":"kernel.ny_vessel.image.refused","level":"info","reason":"{}","input_bytes":{},"planner_exits":1,"planner_released":true,"source_released":true,"free_frames":{},"initial_free_frames":{},"data_owned_frames":{},"table_owned_frames":{},"active_leases":{},"bound_leases":{},"application_started":false}}"#,
                        error.reason(), input_length, restored.free, initial.free, restored.data_owned,
                        restored.table_owned, restored.active_leases, restored.bound_leases
                    ).map_err(|_| "ny_plan_report_failed")?;
                    let next = select_profile(serial, selection::retry)?;
                    *header = announce_launch(serial, next.profile)?;
                    planner::receive_peer(
                        allocator,
                        kernel_cr3,
                        header,
                        screen_slot,
                        serial,
                        session::single,
                    )
                }
                other => other,
            };
            attempt.map_err(|error| error.reason())?
        };
        #[cfg(not(feature = "ny_planned_peer_test"))]
        let peer = {
            #[cfg(feature = "ny_serial_peer_test")]
            let input = Some(receive_peer_text(serial)?);
            #[cfg(not(feature = "ny_serial_peer_test"))]
            let input = None;
            prepare_peer(
                allocator,
                kernel_cr3,
                screen_slot,
                vessel_mode::peering(input),
                &task_image::native(header),
            )?
        };
        Some(peer)
    } else {
        None
    };
    let counts = run_prepared(
        allocator,
        kernel_cr3,
        header,
        mode,
        screen_slot,
        &mut peer,
        serial,
        initial,
        prepared,
    )?;
    // Neither context is used past this point, so the console can move.
    Ok((screen, counts))
}

// Threshold provides a 64 KiB bootstrap stack. Construct the vessel's
// context only after the planner's stack frame has been released. Keep
// the peer and console in their original slots for the entire dispatch.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn run_prepared(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    header: &vessel_header,
    mode: vessel_mode,
    screen_slot: *mut screen_console,
    peer: &mut Option<peer_handoff>,
    serial: &mut serial_port,
    initial: frame_accounting,
    prepared: Option<task_space>,
) -> Result<run_counts, &'static str> {
    let mut circles = circle_table::new();
    let mut tasks = task_table::new();
    let circle = circles
        .create()
        .map_err(|_| "ny_vessel_circle_create_failed")?;
    // A post-boot delivery has already been copied and checked in a fresh
    // task space. Its supervisor receive lease is gone before task entry.
    let mut space = match prepared {
        Some(space) if mode == vessel_mode::console => space,
        Some(_) => return Err("ny_vessel_unexpected_delivery"),
        None => prepare_task_space(allocator, kernel_cr3, &task_image::native(header), None)?,
    };
    // Ask for this run. The cell is in the vessel's own state page and the
    // header stated where; the vessel only reads it. Writing it here is the
    // same kind of act as installing the region: the host prepares memory the
    // vessel will find, and nothing of the choice travels in a register.
    // SAFETY: The writable extent's lease is exclusively held and not yet
    // active, and the header's cell was bounded inside its first page.
    unsafe {
        write_mode_cell(
            space.writable_base,
            header,
            mode,
            space.delivered_input_length(),
        )?
    };
    attach_task_space(&mut circles, circle)?;
    let task = create_task(&mut circles, &mut tasks, circle, &space)?;

    let task_snapshot = tasks
        .snapshot(task)
        .map_err(|_| "ny_vessel_task_snapshot_failed")?;
    let circle_snapshot = circles
        .snapshot(circle)
        .map_err(|_| "ny_vessel_circle_snapshot_failed")?;
    let children = circle_snapshot.children();
    if task_snapshot.identity() != task
        || task_snapshot.state() != task_state::ready
        || task_snapshot.circle() != circle
        || task_snapshot.bounds().entry() != code_address
        || circle_snapshot.identity() != circle
        || children.tasks() != 1
        || children.address_spaces() != 1
        || children.mappings() != circle_mapping_capacity
    {
        return Err("ny_vessel_task_ready_state_invalid");
    }

    // prepare_task_space verified the exact embedded RX bytes and page
    // permissions. Join that image to this ready incarnation and its own
    // root before making any authority visible to the guest.
    let admitted_root = space
        .root
        .root_address()
        .map_err(|_| "ny_vessel_missing_admitted_root")?;
    let channel = rite_channel::try_new_for(task, mode.grant(), mode.authority()?)
        .map_err(|_| "ny_vessel_channel_create_failed")?;
    let mut links = if mode.uses_links() {
        Some(link_session::admit(&mut circles, &tasks, task)?)
    } else {
        None
    };
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.ny_vessel.task.entered","level":"info","origin":"user","run":"{}","grant":{},"mappings":3,"code_permissions":"user_rx","writable_permissions":"user_rw_nx","stack_permissions":"user_rw_nx","guards_absent":true}}"#,
        mode.label(),
        mode.grant()
    );

    let mut context = vessel_context {
        #[cfg(feature = "ny_console_fp_loader_test")]
        cpu: console_cpu::new(),
        circles,
        tasks,
        channel: Some(channel),
        links: links.as_mut().map_or(ptr::null_mut(), ptr::from_mut),
        admitted_root,
        screen: screen_slot,
        current_task: None,
        phase: *mode.phases().first().ok_or("ny_vessel_run_has_no_phases")?,
        header: *header,
        mailbox_alias: space.mailbox_alias(),
        active_root: 0,
        transition_stack_top: 0,
        scratch: [0; page_size as usize],
        console_copy: [0; console_capacity],
        fill_pixels_matched: false,
        console_copy_length: 0,
        mode,
        observations: [vessel_observation::empty(); max_call_count],
        observation_count: 0,
        deliveries_published: 0,
        failure_message_length: 0,
        failure_message_recognised: false,
        kernel_root: paging::entry_address(kernel_cr3),
        address_space_round_trips: 0,
        peer: ptr::null_mut(),
        peer_ran: false,
        body_copy_count: 0,
        body_bytes_copied: 0,
        reply_copy_count: 0,
        console_bytes_committed: 0,
        exit_code: None,
        terminal_reply_copied: false,
    };

    let arena_alias = space.arena_alias();
    context.peer = peer.as_mut().map_or(ptr::null_mut(), ptr::from_mut);
    let entry = if mode.entry_is_peer_door() {
        header.peer_entry
    } else {
        header.entry
    };
    execute_task(&mut context, &space, task, kernel_cr3, entry, true)?;

    check_run_evidence(&context, task, arena_alias)?;
    // The second task is held to the same evidence as the vessel, on its own
    // region and its own task, and the vessel is required to have reported
    // that it handed over at all.
    if let Some(peer) = peer.as_mut() {
        if !context.peer_ran {
            return Err("ny_vessel_peer_never_ran");
        }
        let peer_arena = peer.space.arena_alias();
        check_run_evidence(&peer.context, peer.task, peer_arena)?;
        if !clear_and_verify_bytes(&mut peer.context.console_copy)
            || !clear_and_verify_bytes(&mut peer.context.scratch)
        {
            return Err("ny_vessel_peer_private_storage_clear_failed");
        }
        release_peer(allocator, peer)?;
    } else if context.peer_ran {
        return Err("ny_vessel_peer_ran_without_one");
    }
    context.peer = ptr::null_mut();
    context.links = ptr::null_mut();
    if let Some(session) = links.as_mut() {
        session.retire(&mut context.circles, &context.tasks)?;
    }
    context
        .channel
        .take()
        .ok_or("ny_vessel_channel_missing_at_retirement")?;
    if !clear_and_verify_bytes(&mut context.console_copy)
        || !clear_and_verify_bytes(&mut context.scratch)
    {
        return Err("ny_vessel_private_storage_clear_failed");
    }

    // Capture only after verifying the terminal gate and taking the channel.
    // Defer even a malformed descriptor error until the whole task is retired.
    #[cfg(feature = "ny_console_loader_test")]
    // SAFETY: The guest has exited, the kernel root is restored, and the
    // exclusive writable extent remains live until release_task_space below.
    let output = unsafe { loader::finish_output(&space, context.exit_code, serial) };
    release_task_space(allocator, &mut context.circles, circle, &mut space)?;
    context
        .tasks
        .destroy(&mut context.circles, task)
        .map_err(|_| "ny_vessel_task_destroy_failed")?;
    context
        .circles
        .destroy(circle)
        .map_err(|_| "ny_vessel_circle_destroy_failed")?;

    let final_accounting = allocator.accounting();
    let circle_accounting = context.circles.accounting();
    if final_accounting != initial || !context_retired(&context) || !ready_for_launch(kernel_cr3) {
        return Err("final_ny_vessel_state_mismatch");
    }

    emit_outcomes(serial, &context)?;
    // The second task's own outcomes, after the run it interrupted. It ran
    // between this run's yield and its last write; the transcript reports it
    // after, because every run here reports once it is over.
    if let Some(peer) = peer.as_ref() {
        emit_outcomes(serial, &peer.context)?;
    }
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.ny_vessel.released","level":"info","free_frames":{},"initial_free_frames":{},"data_owned_frames":{},"table_owned_frames":{},"active_circles":{},"active_tasks":{},"active_mappings":{},"channel_retired":true,"region_wiped":true,"transition_stack_wiped":true}}"#,
        final_accounting.free,
        initial.free,
        final_accounting.data_owned,
        final_accounting.table_owned,
        circle_accounting.circles,
        context.tasks.active_count(),
        circle_accounting.mappings
    );
    #[cfg(feature = "ny_console_loader_test")]
    output?;
    // The first write committed before the live question. A late refusal
    // closes input and lets the peer exit through the ordinary cleanup path.
    #[cfg(feature = "ny_filter_peer_test")]
    if let Some(handoff) = peer.as_ref()
        && let vessel_mode::peering(Some(frame)) = &handoff.context.mode
    {
        frame.finish()?;
        #[cfg(feature = "ny_selectable_peer_test")]
        if frame.read_failed() || frame.write_failed() {
            // The exit gate and the independent run evidence both checked
            // the application's actual status. Only report it after both
            // address spaces, grants and stacks have been retired.
            writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.ny_vessel.peer.failed","level":"info","launch":1,"profile":"rot13","operation":"{}","code":1,"deliveries":{},"retired":true}}"#,
                if frame.write_failed() { "WriteFile" } else { "ReadFile" },
                handoff.context.deliveries_published,
            ).map_err(|_| "ny_vessel_peer_report_failed")?;
        }
    }
    Ok(peer.as_ref().map_or_else(run_counts::default, |peer| {
        let context = &peer.context;
        run_counts {
            peers: 1,
            deliveries: context.deliveries_published,
            interrupted_writes: context.observations[..context.observation_count]
                .iter()
                .filter(|observation| observation.status == rite_status::interrupted)
                .count(),
        }
    }))
}

/// Publish the run selector, delivery count or short write result through the kernel alias.
///
/// # Safety
///
/// `writable_base` must be the first page of the exclusively held writable
/// extent. The task must be unstarted or stopped in its own gate.
unsafe fn write_mode_cell(
    writable_base: u64,
    header: &vessel_header,
    mode: vessel_mode,
    delivered_input: Option<usize>,
) -> Result<(), &'static str> {
    let value = mode.cell_value();
    #[cfg(not(feature = "ny_console_loader_test"))]
    let _ = delivered_input;
    #[cfg(feature = "ny_console_loader_test")]
    let value = match delivered_input {
        Some(length) if mode == vessel_mode::console => loader::input_tag | length as u64,
        Some(_) => return Err("console_input_unexpected_mode"),
        None => value,
    };
    // SAFETY: The caller owns this extent until the task can run again.
    unsafe { publish_mode_value(writable_base, header, value) }
}

/// # Safety
///
/// The caller must hold exclusive access to the task's writable extent.
unsafe fn publish_mode_value(
    writable_base: u64,
    header: &vessel_header,
    value: u64,
) -> Result<(), &'static str> {
    let offset = header
        .mode_cell
        .checked_sub(header.layout.writable_address())
        .filter(|offset| *offset + mem::size_of::<u64>() as u64 <= page_size)
        .ok_or("ny_vessel_mode_cell_outside_state_page")?;
    let alias = writable_base
        .checked_add(offset)
        .ok_or("ny_vessel_mode_cell_alias_invalid")?;
    let cell = usize::try_from(alias).map_err(|_| "ny_vessel_mode_cell_alias_invalid")? as *mut u64;
    if !(cell as usize).is_multiple_of(mem::align_of::<u64>()) {
        return Err("ny_vessel_mode_cell_misaligned");
    }
    // SAFETY: The cell is aligned inside the exclusive state page.
    unsafe { ptr::write_volatile(cell, value) };
    compiler_fence(Ordering::SeqCst);
    // SAFETY: The same cell, read back through the same alias.
    if unsafe { ptr::read_volatile(cell) } != value {
        return Err("ny_vessel_mode_cell_not_retained");
    }
    Ok(())
}

fn emit_outcomes(serial: &mut serial_port, context: &vessel_context) -> Result<(), &'static str> {
    if context.mode == vessel_mode::console {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.console_vessel.exited","level":"info","sequence":{},"code":{},"bytes":{},"body_copies":{},"reply_copies":{},"terminal_reply_copied":false}}"#,
            context.observation_count,
            context.exit_code.ok_or("ny_vessel_exit_code_missing")?,
            context.console_bytes_committed,
            context.body_copy_count,
            context.reply_copy_count
        );
        return Ok(());
    }
    // The vessel reports the length and source of text already on the console.
    // The serial peer also records each input and output pair for host replay.
    // Use the saved bytes because the next write can replace the console copy.
    // The region flag identifies text allocated in the runtime arena.
    for index in 0..context.mode.call_count() {
        let observation = &context.observations[index];
        let phase =
            phase_from_index(context.mode, index).ok_or("ny_vessel_observation_index_invalid")?;
        let status = status_label(observation.status)?;
        match phase {
            gate_phase::first_console_write
            | gate_phase::second_console_write
            | gate_phase::third_console_write => {
                let composed_by = if phase == gate_phase::third_console_write {
                    "matrix"
                } else {
                    "ny"
                };
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"kernel.ny_vessel.console.committed","level":"info","sequence":{},"status":"{}","bytes":{},"composed_by":"{}","issued_by":"ny","from_region":{},"carries_delivery":{}}}"#,
                    observation.sequence,
                    status,
                    phase
                        .text(&context.mode)
                        .ok_or("ny_vessel_phase_has_no_text")?
                        .len(),
                    composed_by,
                    phase.composed_in_region(),
                    phase.carries_delivery()
                );
            }
            // `waited` is false deliberately. The vessel asked to wait, and
            // this fixture had the line ready, so no wait was installed. A
            // transcript that claimed otherwise would be claiming a blocking
            // path nothing here exercises.
            // The peer reports the input and its matching commit together.
            gate_phase::input_read(_) if context.mode.entry_is_peer_door() => {}
            gate_phase::input_read(sequence) => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"kernel.ny_vessel.input.delivered","level":"info","sequence":{},"status":"{}","bytes":{},"origin":"human_text","delivery_sequence":{},"waited":false,"read_by":"ny"}}"#,
                    observation.sequence,
                    status,
                    expected_delivered_text.len(),
                    sequence
                );
            }
            // Each write has its own saved bytes, even after the shared
            // console scratch has been reused and cleared.
            gate_phase::peer_console_write(sequence) => {
                if let vessel_mode::peering(Some(frame)) = &context.mode {
                    #[cfg(feature = "ny_selectable_peer_test")]
                    if frame.stream_history().is_some() {
                        // Each write was already reported before accepting its
                        // successor. Report the checked totals after retirement.
                        writeln!(
                            serial,
                            r#"{{"schema":1,"event":"kernel.ny_vessel.peer.stream_closed","level":"info","sequence":{},"status":"{}","bytes":{},"deliveries":{},"grant":{}}}"#,
                            observation.sequence, status, context.console_bytes_committed,
                            context.deliveries_published, observation.grant,
                        ).map_err(|_| "ny_vessel_peer_report_failed")?;
                        continue;
                    }
                    let input =
                        peer_delivery(frame, sequence).ok_or("ny_vessel_missing_peer_text")?;
                    let output = observation
                        .peer_output
                        .ok_or("ny_vessel_missing_peer_output")?;
                    #[cfg(feature = "ny_selectable_peer_test")]
                    if observation.status == rite_status::interrupted {
                        writeln!(
                            serial,
                            r#"{{"schema":1,"event":"kernel.ny_vessel.peer.write_failed","level":"info","sequence":{},"status":"{}","bytes":0,"input_hex":"{input:x}","attempted_hex":"{output:x}","grant":{},"delivery_sequence":{sequence}}}"#,
                            observation.sequence, status, observation.grant,
                        ).map_err(|_| "ny_vessel_peer_report_failed")?;
                        continue;
                    }
                    #[cfg(feature = "ny_selectable_peer_test")]
                    if sequence == 2
                        && let Some(accepted) = frame.short_write()
                    {
                        // The gate verified this prefix before the third
                        // write or retirement could replace the console copy.
                        let committed = peer_text::from_bytes(
                            peer_bytes(&output)
                                .get(..accepted)
                                .ok_or("ny_vessel_short_write_prefix_invalid")?,
                        )?;
                        writeln!(
                            serial,
                            r#"{{"schema":1,"event":"kernel.ny_vessel.peer.write_short","level":"info","sequence":{},"status":"{}","bytes":{},"input_hex":"{input:x}","attempted_hex":"{output:x}","output_hex":"{committed:x}","grant":{},"delivery_sequence":{sequence}}}"#,
                            observation.sequence, status, accepted, observation.grant,
                        ).map_err(|_| "ny_vessel_peer_report_failed")?;
                        continue;
                    }
                    write!(
                        serial,
                        r#"{{"schema":1,"event":"kernel.ny_vessel.peer.committed","level":"info","sequence":{},"status":"{}","bytes":{},"composed_by":"image","issued_by":"binding","from_region":false,"entered_ny":false,"#,
                        observation.sequence,
                        status,
                        peer_bytes(&output).len()
                    ).map_err(|_| "ny_vessel_peer_report_failed")?;
                    if context.mode.is_filter_peer() {
                        write!(
                            serial,
                            r#""input_hex":"{input:x}","output_hex":"{output:x}","#
                        )
                    } else {
                        let ([input], [output]) = (peer_bytes(input), peer_bytes(&output)) else {
                            return Err("ny_vessel_peer_report_failed");
                        };
                        write!(serial, r#""input_byte":{input},"output_byte":{output},"#)
                    }
                    .map_err(|_| "ny_vessel_peer_report_failed")?;
                    writeln!(
                        serial,
                        r#""grant":{},"delivery_sequence":{}}}"#,
                        observation.grant, sequence
                    )
                    .map_err(|_| "ny_vessel_peer_report_failed")?;
                    continue;
                }
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"kernel.ny_vessel.peer.committed","level":"info","sequence":{},"status":"{}","bytes":{},"composed_by":"image","issued_by":"binding","from_region":false,"entered_ny":false}}"#,
                    observation.sequence,
                    status,
                    expected_peer_text.len()
                );
            }
            // What the runtime's failure hook reached the kernel as. The
            // bytes are not echoed and not pinned: they are upstream's prose,
            // and what matters is that they arrived as a rite at all instead
            // of the vessel spinning where nothing could see it.
            gate_phase::failure_console_write => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"kernel.ny_vessel.failure.reported","level":"info","sequence":{},"status":"{}","bytes":{},"composed_by":"runtime","issued_by":"binding","from_region":false,"names_the_cause":{}}}"#,
                    observation.sequence,
                    status,
                    context.failure_message_length,
                    context.failure_message_recognised
                );
            }
            gate_phase::display_fill => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"kernel.ny_vessel.drew","level":"info","sequence":{},"status":"{}","x":{},"y":{},"width":{},"height":{},"pixel_bytes":{},"every_pixel_matched":{},"issued_by":"ny"}}"#,
                    observation.sequence,
                    status,
                    fill_x,
                    fill_y,
                    fill_width,
                    fill_height,
                    fill_body_bytes,
                    context.fill_pixels_matched
                );
            }
            gate_phase::port_declare_refused
            | gate_phase::port_declare
            | gate_phase::endpoint_send
            | gate_phase::send_refused
            | gate_phase::purpose_refused
            | gate_phase::endpoint_receive => {
                let operation = match phase.operation() {
                    Some(rite_operation::port_declare) => "port_declare",
                    Some(rite_operation::endpoint_send) => "endpoint_send",
                    Some(rite_operation::endpoint_receive) => "endpoint_receive",
                    _ => return Err("ny_vessel_invalid_link_operation"),
                };
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"{}","attended":{},"sequence":{},"status":"{}","operation":"{}","depth":{},"bytes":{},"purpose":{},"grant":{}}}"#,
                    context.mode.label(),
                    context.mode.authority()?.who().is_attended(),
                    observation.sequence,
                    status,
                    operation,
                    observation.depth,
                    observation.bytes,
                    observation.purpose,
                    observation.grant
                );
                if observation.grant != observation.remaining {
                    let _ = writeln!(
                        serial,
                        r#"{{"schema":1,"event":"kernel.ny_vessel.revoked","level":"info","run":"{}","after_sequence":{},"withdrawn":{},"remaining":{}}}"#,
                        context.mode.label(),
                        observation.sequence,
                        observation.grant & !observation.remaining,
                        observation.remaining
                    );
                }
            }
            // What the vessel could not have observed: its address space was
            // left and resumed while this rite was being answered. The count
            // is the fixture's, because the vessel has no way to report it.
            gate_phase::processor_yield => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"kernel.ny_vessel.yielded","level":"info","sequence":{},"status":"{}","address_space_round_trips":{},"resumed_in_ny":true,"peer_ran":{},"scheduler_preempted":false}}"#,
                    observation.sequence,
                    status,
                    context.address_space_round_trips,
                    context.peer_ran
                );
            }
            gate_phase::task_exit => {
                let _ = writeln!(
                    serial,
                    r#"{{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":{},"status":"{}","run":"{}","code":{},"returned_from_ny":{}}}"#,
                    observation.sequence,
                    status,
                    context.mode.label(),
                    context.exit_code.ok_or("ny_vessel_exit_code_missing")?,
                    !matches!(context.mode, vessel_mode::peering(_) | vessel_mode::failing)
                );
            }
            gate_phase::application_write | gate_phase::idle => {
                return Err("ny_vessel_idle_observation");
            }
        }
    }
    Ok(())
}

fn status_label(status: rite_status) -> Result<&'static str, &'static str> {
    match status {
        rite_status::ok => Ok("ok"),
        rite_status::would_block => Ok("would_block"),
        rite_status::denied => Ok("denied"),
        rite_status::bad_operation => Ok("bad_operation"),
        rite_status::bad_payload => Ok("bad_payload"),
        rite_status::limit_exceeded => Ok("limit_exceeded"),
        rite_status::interrupted => Ok("interrupted"),
        rite_status::faulted => Err("ny_vessel_status_faulted"),
        // The status is a u16 newtype, so an unknown value is representable.
        // A reply this fixture cannot name is a reply it must not report.
        _ => Err("ny_vessel_status_unknown"),
    }
}

fn validate_observations(
    mode: vessel_mode,
    observations: &[vessel_observation],
) -> Result<(), &'static str> {
    if mode != vessel_mode::console && observations.len() != mode.call_count() {
        return Err("ny_vessel_observation_count_invalid");
    }
    validate_observed_prefix(mode, observations)
}

fn validate_observed_prefix(
    mode: vessel_mode,
    observations: &[vessel_observation],
) -> Result<(), &'static str> {
    let mut expected = mode.grant();
    for (index, observation) in observations.iter().enumerate() {
        let phase = if mode == vessel_mode::console {
            if index + 1 == observations.len() {
                gate_phase::task_exit
            } else {
                gate_phase::application_write
            }
        } else {
            phase_from_index(mode, index).ok_or("ny_vessel_observation_index_invalid")?
        };
        if observation.grant != expected {
            return Err("ny_vessel_wrong_live_grant");
        }
        if mode == vessel_mode::revoked && phase == gate_phase::port_declare {
            expected &= !rite_rights::endpoint_send;
        }
        if matches!(phase, gate_phase::peer_console_write(_))
            && matches!(mode, vessel_mode::peering(Some(_)))
        {
            let input = phase.text(&mode).ok_or("ny_vessel_missing_peer_text")?;
            let output = observation
                .peer_output
                .as_ref()
                .ok_or("ny_vessel_missing_peer_output")?;
            if !phase.accepts_text(&mode, input, peer_bytes(output)) {
                return Err("ny_vessel_peer_message_invalid");
            }
        } else if observation.peer_output.is_some() {
            return Err("ny_vessel_unexpected_peer_output");
        }
        if observation.remaining != expected
            || observation.sequence != mode.sequence_at(index)?
            || observation.status != phase.expected_status(&mode)
        {
            return Err("ny_vessel_observation_mismatch");
        }
    }
    Ok(())
}

/// Reads the payload header the build stage wrote, and refuses anything whose
/// stated addresses do not lie inside the one code page this fixture maps.
fn read_header(launch_profile: profile) -> Result<vessel_header, &'static str> {
    let carrier = launch_profile.carrier();
    let start = carrier.header_start;
    let end = carrier.header_end;
    let length = (end as usize)
        .checked_sub(start as usize)
        .ok_or("ny_vessel_header_extent_invalid")?;
    if length != header_words * mem::size_of::<u64>()
        || !(start as usize).is_multiple_of(mem::align_of::<u64>())
    {
        return Err("ny_vessel_header_extent_invalid");
    }
    let mut words = [0u64; header_words];
    for (index, word) in words.iter_mut().enumerate() {
        // SAFETY: The checked immutable header extent covers these words and
        // lives in this kernel's read-only data for the whole proof.
        *word = unsafe { ptr::read_volatile((start as *const u64).add(index)) };
    }
    let payload_start = carrier.payload_start;
    let payload_end = carrier.payload_end;
    let carried = (payload_end as usize)
        .checked_sub(payload_start as usize)
        .ok_or("ny_vessel_payload_extent_invalid")?;
    checked_header(words, carried, launch_profile)
}

/// Both the embedded wrapper and the read-only approval catalog supply
/// this layout. A received file never supplies its own continuation addresses.
fn checked_header(
    words: [u64; header_words],
    carried: usize,
    launch_profile: profile,
) -> Result<vessel_header, &'static str> {
    let layout = vessel_layout::from_magic(words[0])?;
    let header = vessel_header {
        profile: launch_profile,
        layout,
        image_length: words[1],
        entry: words[2],
        peer_entry: words[3],
        console_return: words[4],
        input_return: words[5],
        yield_return: words[6],
        exit_return: words[7],
        failed: words[8],
        mode_cell: words[9],
        fill_return: words[10],
        declare_return: words[11],
        send_return: words[12],
        receive_return: words[13],
    };
    let code_end = code_address
        .checked_add(header.image_length)
        .ok_or("ny_vessel_image_extent_invalid")?;
    #[cfg(feature = "ny_filter_peer_test")]
    let state_limit = if launch_profile == profile::filter {
        filter::state_limit as u64
    } else {
        page_size
    };
    #[cfg(not(feature = "ny_filter_peer_test"))]
    let state_limit = page_size;
    if header.image_length == 0
        || header.image_length > layout.code_pages * page_size
        || carried as u64 != header.image_length
        || header.entry != code_address
        || ![
            header.peer_entry,
            header.console_return,
            header.input_return,
            header.yield_return,
            header.exit_return,
            header.failed,
            header.fill_return,
            header.declare_return,
            header.send_return,
            header.receive_return,
        ]
        .iter()
        .all(|address| (code_address..code_end).contains(address))
        || !layout.valid_mode_cell(header.mode_cell)
        || header.mode_cell >= layout.writable_address() + state_limit
    {
        return Err("ny_vessel_header_addresses_invalid");
    }
    Ok(header)
}

fn create_task(
    circles: &mut circle_table,
    tasks: &mut task_table,
    circle: circle_id,
    space: &task_space,
) -> Result<task_identity, &'static str> {
    let stack_address = space.stack_address;
    let stack_top = space.layout.stack_top(stack_address);
    let code_length =
        u64::try_from(space.payload_length).map_err(|_| "ny_vessel_code_length_invalid")?;
    let code_end = code_address
        .checked_add(code_length)
        .filter(|end| *end <= space.layout.writable_address())
        .ok_or("ny_vessel_code_length_invalid")?;
    let bounds = task_bounds::new(
        code_address,
        code_end,
        code_address,
        stack_address,
        stack_top,
        stack_top,
    )
    .ok_or("ny_vessel_task_bounds_invalid")?;
    let principal = fixture_principal_id::new(1).ok_or("ny_vessel_principal_invalid")?;
    tasks
        .create(
            circles,
            task_binding::new(
                circle,
                principal,
                synthetic_origin_metadata::human_role_fixture,
                bounds,
            ),
        )
        .map_err(|_| "ny_vessel_task_create_failed")
}

fn prepare_task_space(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    image: &task_image<'_>,
    delivery: Option<task_delivery<'_>>,
) -> Result<task_space, &'static str> {
    let header = image.header;
    // Optional input extends the private NX extent after the mailbox, as do
    // the planner's NX input pages. Every root retains a full guard below
    // the stack and the original three mappings.
    let layout = header.layout;
    let image_code_pages = layout.code_pages;
    let image_writable_address = layout.writable_address();
    let writable_pages = image.writable_pages();
    #[cfg(feature = "ny_console_loader_test")]
    let input = delivery.as_ref().and_then(|file| file.input);
    #[cfg(feature = "ny_console_loader_test")]
    let writable_pages = writable_pages + loader::extra_pages(input);
    let stack_address = image_writable_address + (writable_pages + 1) * page_size;
    let stack_top = layout.stack_top(stack_address);
    let code = allocate_pages(
        allocator,
        image_code_pages,
        "ny_vessel_code_frame_allocation_failed",
    )?;
    // State, region and mailbox are one extent: they are contiguous, share
    // permissions, and a circle admits three mappings in total, which code and
    // stack would otherwise exhaust. The mailbox being inside the vessel's own
    // writable memory is not a weakening -- the dispatcher reads it through
    // this kernel's physical alias and copies admitted bodies rather than
    // trusting it, and a vessel may write anywhere in its own pages regardless.
    let writable = allocate_pages(
        allocator,
        writable_pages,
        "ny_vessel_writable_frame_allocation_failed",
    )?;
    let stack = allocate_pages(
        allocator,
        layout.stack_pages,
        "ny_vessel_stack_frame_allocation_failed",
    )?;
    let code_range = code.range().ok_or("ny_vessel_code_frame_extent_missing")?;
    let writable_range = writable
        .range()
        .ok_or("ny_vessel_writable_frame_extent_missing")?;
    let stack_range = stack
        .range()
        .ok_or("ny_vessel_stack_frame_extent_missing")?;
    if code_range == writable_range
        || code_range == stack_range
        || writable_range == stack_range
        || !range_is_zero(code_range, image_code_pages * page_size)
        || !range_is_zero(writable_range, writable_pages * page_size)
        || !range_is_zero(stack_range, layout.stack_pages * page_size)
    {
        return Err("ny_vessel_private_frames_not_distinct_and_clear");
    }
    let payload_start = match delivery {
        Some(file) if file.rx.len() as u64 == header.image_length => file.rx.as_ptr(),
        Some(_) => return Err("ny_vessel_delivery_extent_invalid"),
        None if cfg!(feature = "ny_console_loader_test") => {
            return Err("ny_vessel_delivery_missing");
        }
        None => image.payload_start(),
    };
    // SAFETY: The allocator grants the exclusive code lease and the
    // header-checked immutable payload fits wholly in it.
    let payload_length = unsafe {
        copy_payload(
            payload_start,
            usize::try_from(header.image_length).map_err(|_| "ny_vessel_image_extent_invalid")?,
            code_range,
            layout,
        )?
    };

    #[cfg(feature = "ny_console_loader_test")]
    if let Some(bytes) = input {
        // SAFETY: The exclusive, clear writable lease is still unmapped
        // and the source remains in a disjoint supervisor receive lease.
        unsafe { loader::populate(bytes, writable_range, layout)? };
    }

    #[cfg(feature = "ny_planned_peer_test")]
    // SAFETY: Both exclusive leases are clear apart from the template
    // just copied. No user mappings exist yet.
    unsafe {
        planner::populate(
            header.profile,
            &image.source,
            code_range,
            writable_range,
            payload_length,
        )?
    };

    // SAFETY: The published allocator serializes the proof, and the callback
    // clears every exclusive table extent before publication.
    let mut root = unsafe {
        address_space::create(allocator, kernel_cr3, |range| {
            memory::clear_and_verify(range)
        })
    }
    .map_err(|_| "ny_vessel_address_space_create_failed")?;
    let permissions = image.image_permissions();
    root.map_owned_extent(allocator, code_address, code, permissions)
        .map_err(|_| "ny_vessel_code_mapping_failed")?;
    root.map_owned_extent(
        allocator,
        image_writable_address,
        writable,
        paging::page_permissions {
            user: true,
            writable: true,
            executable: false,
        },
    )
    .map_err(|_| "ny_vessel_writable_mapping_failed")?;
    root.map_owned_extent(
        allocator,
        stack_address,
        stack,
        paging::page_permissions {
            user: true,
            writable: true,
            executable: false,
        },
    )
    .map_err(|_| "ny_vessel_stack_mapping_failed")?;
    root.validate_all_mappings()
        .map_err(|_| "ny_vessel_address_space_validation_failed")?;
    for page in 0..image_code_pages {
        validate_mapping(
            root.validate_mapping(code_address + page * page_size)
                .map_err(|_| "ny_vessel_code_mapping_walk_failed")?,
            code_range.base + page * page_size,
            false,
            permissions.page(page as usize).executable,
        )?;
    }
    for page in 0..writable_pages {
        validate_mapping(
            root.validate_mapping(image_writable_address + page * page_size)
                .map_err(|_| "ny_vessel_writable_mapping_walk_failed")?,
            writable_range.base + page * page_size,
            true,
            false,
        )?;
    }
    for page in 0..layout.stack_pages {
        validate_mapping(
            root.validate_mapping(stack_address + page * page_size)
                .map_err(|_| "ny_vessel_stack_mapping_walk_failed")?,
            stack_range.base + page * page_size,
            true,
            false,
        )?;
    }
    // The gaps, not the neighbours: the code extent is followed immediately by
    // the writable extent, and the extent is followed by the stack's guard.
    // The window base below the code and the page above the stack complete it.
    for guard in [
        user_window_address,
        image_writable_address + writable_pages * page_size,
        stack_top,
    ] {
        if root.validate_absent(guard).is_err() {
            return Err("ny_vessel_guard_mapping_present");
        }
    }
    #[cfg(feature = "ny_planned_peer_test")]
    let matches = match &image.source {
        planner::source::prepared(plan) => plan.verify(|offset, bytes| {
            payload_matches(bytes.as_ptr(), bytes.len(), code_range.base + offset as u64)
        }),
        _ => payload_matches(payload_start, payload_length, code_range.base),
    };
    #[cfg(not(feature = "ny_planned_peer_test"))]
    let matches = payload_matches(payload_start, payload_length, code_range.base);
    if !matches {
        return Err("ny_vessel_payload_copy_mismatch");
    }
    Ok(task_space {
        profile: header.profile,
        layout,
        #[cfg(feature = "ny_console_loader_test")]
        input_length: input.map(<[u8]>::len),
        #[cfg(feature = "ny_console_loader_test")]
        output: None,
        root,
        code_page: code_range.base,
        writable_base: writable_range.base,
        stack_page: stack_range.base,
        stack_address,
        payload_length,
    })
}

fn attach_task_space(circles: &mut circle_table, circle: circle_id) -> Result<(), &'static str> {
    circles
        .attach_child(circle, circle_child_kind::address_space)
        .map_err(|_| "ny_vessel_root_attachment_failed")?;
    if circles
        .attach_children(circle, circle_child_kind::mapping, circle_mapping_capacity)
        .is_err()
    {
        circles
            .detach_child(circle, circle_child_kind::address_space)
            .map_err(|_| "ny_vessel_root_attachment_rollback_failed")?;
        return Err("ny_vessel_mapping_attachment_failed");
    }
    Ok(())
}

fn allocate_pages<'allocator>(
    allocator: &mut frame_allocator<'allocator>,
    pages: u64,
    reason: &'static str,
) -> Result<frame_lease, &'static str> {
    let pages = usize::try_from(pages).map_err(|_| reason)?;
    // SAFETY: The allocator is the sole authority for the callback range and
    // the fixed clearer consumes and verifies the complete extent now.
    unsafe {
        allocator.allocate_with(pages, 1, frame_purpose::data, |range| {
            memory::clear_and_verify(range)
        })
    }
    .map_err(|_| reason)
}

unsafe fn copy_payload(
    start: *const u8,
    length: usize,
    destination: physical_range,
    layout: vessel_layout,
) -> Result<usize, &'static str> {
    let image_code_pages = layout.code_pages;
    if length == 0
        || length > (image_code_pages * page_size) as usize
        || destination.length != image_code_pages * page_size
    {
        return Err("ny_vessel_payload_extent_invalid");
    }
    let destination = usize::try_from(destination.base)
        .map_err(|_| "ny_vessel_payload_destination_invalid")? as *mut u8;
    // SAFETY: The caller supplies an exclusive extent and the header-checked
    // immutable payload range fits without overlap.
    unsafe { ptr::copy_nonoverlapping(start, destination, length) };
    compiler_fence(Ordering::SeqCst);
    Ok(length)
}

fn payload_matches(start: *const u8, length: usize, destination: u64) -> bool {
    let Ok(destination) = usize::try_from(destination) else {
        return false;
    };
    for offset in 0..length {
        // SAFETY: Both ranges cover the checked payload length.
        let expected = unsafe { ptr::read(start.add(offset)) };
        let actual = unsafe { ptr::read_volatile((destination as *const u8).add(offset)) };
        if actual != expected {
            return false;
        }
    }
    true
}

/// Reads the vessel's region through this kernel's alias and requires the
/// message to be there, NUL-terminated, as the vessel's first allocation.
fn region_holds_message(arena_alias: u64) -> bool {
    let Ok(base) = usize::try_from(arena_alias) else {
        return false;
    };
    for (offset, expected) in expected_first_text.iter().enumerate() {
        // SAFETY: The region page is identity mapped and this fixture retains
        // its exclusive lease until release.
        let actual = unsafe { ptr::read_volatile((base as *const u8).add(offset)) };
        if actual != *expected {
            return false;
        }
    }
    // SAFETY: The terminator lies inside the same exclusively held page.
    unsafe { ptr::read_volatile((base as *const u8).add(expected_first_text.len())) == 0 }
}

/// Looks for a NUL-terminated run of `text` anywhere in the region. The first
/// message is at the base because it is the first allocation, but a later
/// composition lands wherever the bump pointer had reached by then, so finding
/// it is a search rather than an offset. Used in both directions: the composed
/// messages must be present and the quoted one must be absent.
fn region_contains(arena_alias: u64, text: &[u8]) -> bool {
    let Ok(base) = usize::try_from(arena_alias) else {
        return false;
    };
    let page = page_size as usize;
    if text.is_empty() || text.len() >= page {
        return false;
    }
    for start in 0..page - text.len() {
        let mut matched = true;
        for (offset, expected) in text.iter().enumerate() {
            // SAFETY: The region page is identity mapped and this fixture
            // retains its exclusive lease until release.
            let actual = unsafe { ptr::read_volatile((base as *const u8).add(start + offset)) };
            if actual != *expected {
                matched = false;
                break;
            }
        }
        // SAFETY: `start + text.len()` is below the page end, inside the same
        // exclusively held page.
        if matched
            && unsafe { ptr::read_volatile((base as *const u8).add(start + text.len())) } == 0
        {
            return true;
        }
    }
    false
}

/// Requires the region to begin with `text`. The failing run exhausts the
/// region by concatenating, so its first allocation is still at the base; a run
/// that failed for some other reason would not leave this there.
fn region_starts_with(arena_alias: u64, text: &[u8]) -> bool {
    let Ok(base) = usize::try_from(arena_alias) else {
        return false;
    };
    if text.is_empty() || text.len() >= page_size as usize {
        return false;
    }
    for (offset, expected) in text.iter().enumerate() {
        // SAFETY: The region page is identity mapped and this fixture retains
        // its exclusive lease until release.
        let actual = unsafe { ptr::read_volatile((base as *const u8).add(offset)) };
        if actual != *expected {
            return false;
        }
    }
    true
}

/// Requires the region to hold nothing at all. The peer never enters Ny, so
/// it never installs or allocates from a region, and anything found here
/// would mean this task did more than it was entered to do.
fn region_is_untouched(arena_alias: u64) -> bool {
    let Ok(base) = usize::try_from(arena_alias) else {
        return false;
    };
    for offset in 0..page_size as usize {
        // SAFETY: The region page is identity mapped and this fixture retains
        // its exclusive lease until release.
        if unsafe { ptr::read_volatile((base as *const u8).add(offset)) } != 0 {
            return false;
        }
    }
    true
}

fn validate_mapping(
    evidence: mapping_evidence,
    physical_address: u64,
    writable: bool,
    executable: bool,
) -> Result<(), &'static str> {
    if evidence.physical_address != physical_address
        || !evidence.permissions.present
        || !evidence.permissions.user
        || evidence.permissions.writable != writable
        || evidence.permissions.executable != executable
    {
        return Err("ny_vessel_mapping_permissions_invalid");
    }
    Ok(())
}

/// Enters the second task and runs it to completion while the vessel is
/// parked at its yield, then puts everything back as the vessel left it.
///
/// The nesting is deliberate and its cost is explicit. Three single-use cells
/// and the reentry latch belong to one execution at a time, so each is saved,
/// cleared for the inner task, and restored afterwards. The latch in
/// particular is released across this window: it means "a dispatch is in
/// progress on this context", and the inner task legitimately begins its own.
/// The window is exactly the peer's lifetime, during which the vessel cannot
/// run -- it is parked in the gate with its frame on its own privilege stack,
/// which is why the peer needs a stack of its own and why its frames cannot
/// reach the vessel's.
fn run_peer_while_parked(context: &mut vessel_context) -> Result<(), &'static str> {
    // SAFETY: The pointer was published by `run_once`, whose frame outlives
    // this dispatch, and nothing else holds a reference to that handoff while
    // this single-BSP fixture is inside the gate.
    let handoff = unsafe { &mut *context.peer };
    if context.peer_ran
        || handoff.privilege_stack_top == 0
        || handoff.privilege_stack_top & 0x0f != 0
        || !handoff.context.mode.entry_is_peer_door()
    {
        return Err("ny_vessel_peer_handoff_invalid");
    }
    let vessel_root = paging::entry_address(paging::read_cr3());
    let vessel_stack_top = context.transition_stack_top;
    if vessel_root == context.kernel_root || vessel_stack_top == 0 {
        return Err("ny_vessel_peer_departure_state_invalid");
    }

    // SAFETY: Single-BSP, interrupts excluded; these are this fixture's own
    // cells and the values belong to the parked vessel's own completion.
    let saved_stack = unsafe { ptr::read_volatile(ptr::addr_of!(saved_kernel_stack)) };
    // SAFETY: The same exclusive interval protects the saved TS cell.
    let saved_switched = unsafe { ptr::read_volatile(ptr::addr_of!(saved_task_switched)) };
    let parked = active_context.swap(ptr::null_mut(), Ordering::AcqRel);
    if parked != ptr::from_mut(context) {
        return Err("ny_vessel_peer_context_not_parked");
    }
    // SAFETY: Cleared so the inner entry's own preconditions hold; both are
    // restored below before the vessel resumes.
    unsafe {
        ptr::write_volatile(ptr::addr_of_mut!(saved_kernel_stack), 0);
        ptr::write_volatile(ptr::addr_of_mut!(saved_task_switched), 0);
    }
    gate_active.store(false, Ordering::Release);

    // SAFETY: The peer owns this exact bound privilege-stack lease, and the
    // vessel's own frames stay on the stack selected until now.
    if !unsafe { descriptors::select_privilege_stack_top(handoff.privilege_stack_top) } {
        return Err("ny_vessel_peer_stack_selection_failed");
    }

    let outcome = execute_task(
        &mut handoff.context,
        &handoff.space,
        handoff.task,
        context.kernel_root,
        context.header.peer_entry,
        false,
    );

    // SAFETY: The peer has completed and abandoned its stack; the vessel's
    // frames are still where its own gate left them.
    let stack_restored = unsafe { descriptors::select_privilege_stack_top(vessel_stack_top) };
    // SAFETY: The peer's completion left the kernel root active. The vessel's
    // root is the one read above and its mappings were never withdrawn.
    unsafe { paging::write_cr3(vessel_root) };
    let root_restored = paging::entry_address(paging::read_cr3()) == vessel_root;
    // SAFETY: Restoring the parked vessel's own single-use continuation.
    unsafe {
        ptr::write_volatile(ptr::addr_of_mut!(saved_kernel_stack), saved_stack);
        ptr::write_volatile(ptr::addr_of_mut!(saved_task_switched), saved_switched);
    }
    if active_context
        .compare_exchange(
            ptr::null_mut(),
            parked,
            Ordering::Release,
            Ordering::Relaxed,
        )
        .is_err()
        || gate_active
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
    {
        return Err("ny_vessel_peer_resumption_failed");
    }
    outcome?;
    if !stack_restored || !root_restored {
        return Err("ny_vessel_peer_restore_failed");
    }
    context.peer_ran = true;
    context.address_space_round_trips += 1;
    Ok(())
}

// Bound all machine-to-machine transfers. Only a live response's length
// byte receives a larger budget while the user is typing.
#[cfg(feature = "ny_serial_peer_test")]
const peer_polls: u32 = 1_000_000;

#[cfg(feature = "ny_filter_peer_test")]
fn receive_peer_text(serial: &mut serial_port) -> Result<peer_input, &'static str> {
    peer_input::receive(|bytes| {
        serial
            .receive_bounded(bytes, peer_polls)
            .map_err(|_| "ny_vessel_peer_input_failed")
    })
}

#[cfg(feature = "ny_selectable_peer_test")]
fn receive_key_text(serial: &mut serial_port) -> Result<peer_input, &'static str> {
    peer_input::receive_key(|bytes| {
        serial
            .receive_bounded(bytes, peer_polls)
            .map_err(|_| "ny_vessel_peer_input_failed")
    })
}

/// Settle one complete stream pair before reusing its two observation
/// slots. The channel, Win64 caller and accounting remain live throughout.
#[cfg(feature = "ny_selectable_peer_test")]
fn resume_stream(context: &mut vessel_context) -> Result<bool, &'static str> {
    let mode = context.mode;
    let vessel_mode::peering(Some(frame)) = &mut context.mode else {
        return Err("ny_vessel_stream_mode_invalid");
    };
    let (prior, bytes) = frame
        .stream_history()
        .ok_or("ny_vessel_stream_mode_invalid")?;
    let delivery = prior + 1;
    let sequence = 2 * delivery;
    let input = frame.delivery(1).ok_or("ny_vessel_missing_peer_text")?;
    let write = &context.observations[1];
    let output = write.peer_output.ok_or("ny_vessel_missing_peer_output")?;
    let capacity = output.as_bytes().len();
    let grant = write.grant;
    if context.observation_count != 2
        || context.deliveries_published != delivery
        || context.body_copy_count != sequence
        || context.body_bytes_copied != delivery * session_input_request_size + bytes + capacity
        || context.reply_copy_count != sequence - 1
        || context.console_bytes_committed != bytes + capacity
        || &context.console_copy[..context.console_copy_length] != output.as_bytes()
    {
        return Err("ny_vessel_stream_pair_invalid");
    }
    validate_observed_prefix(mode, &context.observations[..2])?;

    let mut serial = serial_port::com1();
    let more = if !serial.receive_idle() {
        // Do not consume a response queued before this commit. As with
        // other late errors, report the refusal only after a clean exit.
        frame.resume_stream(|_| Err("ny_vessel_peer_input_early"))?
    } else {
        writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.ny_vessel.peer.stream","level":"info","sequence":{sequence},"delivery_sequence":{delivery},"capacity":{capacity},"input_hex":"{input:x}","output_hex":"{output:x}","grant":{grant}}}"#
        ).map_err(|_| "ny_vessel_peer_report_failed")?;
        let mut polls = 100_000_000;
        frame.resume_stream(|body| {
            let budget = mem::replace(&mut polls, peer_polls);
            serial
                .receive_bounded(body, budget)
                .map_err(|_| "ny_vessel_peer_input_failed")
        })?
    };
    // The binding checks the next request against the actual length
    // returned by WriteFile in either case, including the final EOF.
    publish_filter_state(context, if more { 5 } else { 6 })?;
    if more {
        context.observations[..2].fill(vessel_observation::empty());
        context.observation_count = 0;
    }
    Ok(more)
}

/// Only the opt-in filter can stop here. The current console rite is settled
/// and its bytes have been captured. No other task may enter this BSP's gate.
/// Keep the line wait finite even if the host disappears.
#[cfg(feature = "ny_filter_peer_test")]
fn resume_filter(context: &mut vessel_context) -> Result<(), &'static str> {
    let vessel_mode::peering(Some(frame)) = &mut context.mode else {
        return Ok(());
    };
    let Some(capacity) = frame.waiting_capacity() else {
        return Ok(());
    };
    let delivery = frame.delivery_count();
    let sequence = 2 * delivery;
    let write = &context.observations[sequence - 1];
    let attempted = write.peer_output.ok_or("ny_vessel_missing_peer_output")?;
    let output = peer_text::from_bytes(&context.console_copy[..context.console_copy_length])?;
    if context.observation_count != sequence
        || write.sequence != sequence as u64
        || write.status != rite_status::ok
        || context.deliveries_published != delivery
        || output.as_bytes().len() != capacity
        || attempted.as_bytes().get(..capacity) != Some(output.as_bytes())
    {
        return Err("ny_vessel_peer_prompt_order");
    }

    // COM1 is already configured. Reinitializing it here would clear its FIFO.
    let mut serial = serial_port::com1();
    #[cfg(feature = "ny_selectable_peer_test")]
    if delivery == 2 && !serial.receive_idle() {
        // Preserve the short count and EOF. Report the refusal after retirement.
        return frame.resume(|_| Err("ny_vessel_peer_input_early"));
    }
    writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":{sequence},"delivery_sequence":{delivery},"capacity":{capacity},"output_hex":"{output:x}"}}"#
    ).map_err(|_| "ny_vessel_peer_report_failed")?;
    let mut polls = 100_000_000;
    frame.resume(|bytes| {
        let budget = mem::replace(&mut polls, peer_polls);
        serial
            .receive_bounded(bytes, budget)
            .map_err(|_| "ny_vessel_peer_input_failed")
    })?;

    if delivery == 1 && (frame.delivery_count() == 2 || frame.read_failed()) {
        publish_filter_state(context, context.mode.cell_value())?;
    }
    Ok(())
}

#[cfg(feature = "ny_filter_peer_test")]
fn publish_filter_state(context: &vessel_context, value: u64) -> Result<(), &'static str> {
    // The mailbox follows the state pages in the task's private allocation.
    let base = context
        .mailbox_alias
        .checked_sub(context.header.profile.mailbox_offset())
        .ok_or("ny_vessel_mode_cell_alias_invalid")?;
    // SAFETY: The peer is stopped in its exclusive gate and owns the extent.
    // publish_mode_value checks the state-page offset, alignment and readback.
    unsafe { publish_mode_value(base, &context.header, value) }
}

#[cfg(all(feature = "ny_serial_peer_test", not(feature = "ny_filter_peer_test")))]
fn receive_peer_text(serial: &mut serial_port) -> Result<peer_input, &'static str> {
    let mut byte = [0];
    serial
        .receive_bounded(&mut byte, peer_polls)
        .map_err(|_| "ny_vessel_peer_input_failed")?;
    if !(b' '..=b'~').contains(&byte[0]) {
        return Err("ny_vessel_peer_input_not_printable");
    }
    Ok(byte[0])
}

/// Prepares the second task: its own circle, address space, mailbox and
/// privilege stack, and a context in the peering mode. Everything is built
/// here because only this scope holds the allocator; the parked vessel's
/// dispatch does nothing but enter what this left ready.
fn prepare_peer(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    screen: *mut screen_console,
    mode: vessel_mode,
    image: &task_image<'_>,
) -> Result<peer_handoff, &'static str> {
    let header = image.header;
    let mut circles = circle_table::new();
    let mut tasks = task_table::new();
    let circle = circles
        .create()
        .map_err(|_| "ny_vessel_peer_circle_create_failed")?;
    let space = prepare_task_space(allocator, kernel_cr3, image, None)?;
    // SAFETY: The extent's lease is exclusively held and not yet active, and
    // the header's cell was bounded inside its first page.
    unsafe {
        write_mode_cell(
            space.writable_base,
            header,
            mode,
            space.delivered_input_length(),
        )?
    };
    attach_task_space(&mut circles, circle)?;
    let task = create_task(&mut circles, &mut tasks, circle, &space)?;
    // Only the serial profile adds the read right. Neither peer can yield.
    let channel = rite_channel::try_new(task, mode.grant())
        .map_err(|_| "ny_vessel_peer_channel_create_failed")?;
    let privilege_stack = allocate_pages(
        allocator,
        privilege_stack_pages,
        "ny_vessel_peer_privilege_stack_allocation_failed",
    )?;
    let privilege_stack_top = privilege_stack
        .range()
        .and_then(|range| range.end())
        .ok_or("ny_vessel_peer_privilege_stack_extent_missing")?;
    if privilege_stack_top & 0x0f != 0 {
        return Err("ny_vessel_peer_privilege_stack_misaligned");
    }
    let context = vessel_context {
        #[cfg(feature = "ny_console_fp_loader_test")]
        cpu: console_cpu::new(),
        circles,
        tasks,
        channel: Some(channel),
        links: ptr::null_mut(),
        admitted_root: space
            .root
            .root_address()
            .map_err(|_| "ny_vessel_peer_root_missing")?,
        screen,
        current_task: None,
        phase: *mode.phases().first().ok_or("ny_vessel_run_has_no_phases")?,
        header: *header,
        mailbox_alias: space.mailbox_alias(),
        active_root: 0,
        transition_stack_top: 0,
        scratch: [0; page_size as usize],
        console_copy: [0; console_capacity],
        fill_pixels_matched: false,
        console_copy_length: 0,
        mode,
        observations: [vessel_observation::empty(); max_call_count],
        observation_count: 0,
        deliveries_published: 0,
        failure_message_length: 0,
        failure_message_recognised: false,
        kernel_root: paging::entry_address(kernel_cr3),
        address_space_round_trips: 0,
        peer: ptr::null_mut(),
        peer_ran: false,
        body_copy_count: 0,
        body_bytes_copied: 0,
        reply_copy_count: 0,
        console_bytes_committed: 0,
        exit_code: None,
        terminal_reply_copied: false,
    };
    Ok(peer_handoff {
        context,
        space,
        task,
        circle,
        privilege_stack,
        privilege_stack_top,
    })
}

fn context_retired(context: &vessel_context) -> bool {
    let accounting = context.circles.accounting();
    accounting.circles == 0
        && accounting.tasks == 0
        && accounting.address_spaces == 0
        && accounting.mappings == 0
        && context.tasks.active_count() == 0
        && context.channel.is_none()
        && context.current_task.is_none()
        && context.mailbox_alias == 0
        && context.active_root == 0
        && context.transition_stack_top == 0
}

/// Returns everything the second task held. Its frames are released with the
/// same clearing contract as the vessel's, including the privilege stack its
/// own gate frames were pushed onto.
fn release_peer(
    allocator: &mut frame_allocator<'_>,
    peer: &mut peer_handoff,
) -> Result<(), &'static str> {
    peer.context
        .channel
        .take()
        .ok_or("ny_vessel_peer_channel_missing_at_retirement")?;
    release_task_space(
        allocator,
        &mut peer.context.circles,
        peer.circle,
        &mut peer.space,
    )?;
    let task = peer.task;
    let circle = peer.circle;
    let (tasks, circles) = (&mut peer.context.tasks, &mut peer.context.circles);
    tasks
        .destroy(circles, task)
        .map_err(|_| "ny_vessel_peer_task_destroy_failed")?;
    circles
        .destroy(circle)
        .map_err(|_| "ny_vessel_peer_circle_destroy_failed")?;
    // SAFETY: The peer has completed, abandoned this stack and is no longer
    // selected in the TSS, so the lease is inactive and exclusively held.
    unsafe {
        allocator.release_with(&mut peer.privilege_stack, |range| {
            memory::clear_and_verify(range)
        })
    }
    .map_err(|_| "ny_vessel_peer_privilege_stack_release_failed")?;
    peer.privilege_stack_top = 0;
    if !context_retired(&peer.context) {
        return Err("ny_vessel_peer_retirement_invalid");
    }
    Ok(())
}

/// How many pages a privilege-transition stack takes, from the size the
/// descriptor tables state rather than a number repeated here.
const privilege_stack_pages: u64 = descriptors::privilege_stack_size as u64 / page_size;

/// What every run of this image must leave behind. The vessel's runs and
/// the second task's are all checked here, so none of them is held to a
/// copy of these conditions that could drift from the others.
fn check_run_evidence(
    context: &vessel_context,
    task: task_identity,
    arena_alias: u64,
) -> Result<(), &'static str> {
    let mode = context.mode;
    let exited = context
        .tasks
        .snapshot(task)
        .map_err(|_| "ny_vessel_task_final_snapshot_failed")?;
    // Each body is copied once. The working run copies three messages, the
    // input request and the exit payload; the failing run copies the runtime's
    // message and the exit payload, and its message length is whatever
    // arrived, so it is taken from the run rather than stated here.
    let (prior_deliveries, prior_bytes) = mode.prior_input();
    let (expected_body_bytes, expected_console_bytes, expected_deliveries, expected_round_trips) =
        match mode {
            #[cfg(feature = "ny_planned_peer_test")]
            vessel_mode::planning => (8, 0, 0, 0),
            vessel_mode::console => {
                let count = context.observation_count;
                if !(1..=max_call_count).contains(&count) {
                    return Err("console_vessel_call_count_invalid");
                }
                let bytes =
                    context.observations[..count - 1]
                        .iter()
                        .try_fold(0usize, |sum, call| {
                            let length = call.bytes as usize;
                            if !(1..=console_capacity).contains(&length) {
                                return Err("console_vessel_write_length_invalid");
                            }
                            Ok(sum + length)
                        })?;
                (bytes + mem::size_of::<u64>(), bytes, 0, 0)
            }
            vessel_mode::speaking => (
                expected_first_text.len()
                    + expected_second_text.len()
                    + session_input_request_size
                    + expected_third_text.len()
                    + mem::size_of::<u64>(),
                expected_first_text.len() + expected_second_text.len() + expected_third_text.len(),
                1,
                1,
            ),
            // The failing run never reaches the yield: it exhausts the region
            // before it gets there.
            vessel_mode::failing => (
                context.failure_message_length + mem::size_of::<u64>(),
                context.failure_message_length,
                0,
                0,
            ),
            vessel_mode::peering(Some(input)) => {
                #[cfg(feature = "ny_filter_peer_test")]
                let (length, count) = (
                    prior_bytes + input.len(),
                    prior_deliveries + input.delivery_count(),
                );
                #[cfg(not(feature = "ny_filter_peer_test"))]
                let (length, count) = (prior_bytes + peer_bytes(&input).len(), 1);
                (
                    count * session_input_request_size + length + mem::size_of::<u64>(),
                    if mode.write_failed() || mode.short_write().is_some() {
                        // Only the second attempt can be interrupted or short.
                        length
                            - peer_delivery(&input, 2)
                                .ok_or("ny_vessel_missing_peer_text")
                                .map(peer_bytes)?
                                .len()
                            + mode.short_write().unwrap_or(0)
                    } else {
                        length
                    },
                    count,
                    0,
                )
            }
            vessel_mode::peering(None) => (
                expected_peer_text.len() + mem::size_of::<u64>(),
                expected_peer_text.len(),
                0,
                0,
            ),
            // The patch and the exit status, and nothing else: the drawing
            // run speaks no console text, asks for no input and never parks.
            vessel_mode::drawing => (
                mem::size_of::<rite_display_patch_v1>() + fill_body_bytes + mem::size_of::<u64>(),
                0,
                0,
                0,
            ),
            vessel_mode::linking => (
                2 * declaration_size + send_size + 2 * request_size + 8,
                0,
                0,
                0,
            ),
            // Both denial paths must leave the send body unread.
            vessel_mode::unattended | vessel_mode::revoked => (2 * declaration_size + 8, 0, 0, 0),
        };
    let retained = if mode == vessel_mode::console {
        context.observation_count
    } else {
        mode.call_count()
    };
    let call_count = 2 * prior_deliveries + retained;
    if exited.state() != task_state::exited
        || context.phase != gate_phase::idle
        || context.observation_count != retained
        || context.body_copy_count
            != call_count - usize::from(mode.phases().contains(&gate_phase::send_refused))
        || context.body_bytes_copied != expected_body_bytes
        || context.reply_copy_count != call_count - 1
        || context.console_bytes_committed != expected_console_bytes
        || context.deliveries_published != expected_deliveries
        || context.address_space_round_trips != expected_round_trips
        || !context
            .exit_code
            .is_some_and(|code| mode.accepts_exit(code))
        || context.terminal_reply_copied
        || !scratch_is_zero(&context.scratch)
    {
        return Err("ny_vessel_completion_evidence_invalid");
    }
    match mode {
        // The drawing run leaves no console text behind to compare: what it
        // produced went into a patch, and the patch was checked as it was
        // answered.
        #[cfg(feature = "ny_planned_peer_test")]
        vessel_mode::planning => {}
        vessel_mode::console
        | vessel_mode::drawing
        | vessel_mode::linking
        | vessel_mode::unattended
        | vessel_mode::revoked => {}
        vessel_mode::speaking => {
            if context.console_copy_length != expected_third_text.len()
                || context.console_copy[..context.console_copy_length] != *expected_third_text
            {
                return Err("ny_vessel_last_message_invalid");
            }
        }
        vessel_mode::peering(_) => {
            if mode.write_failed() {
                let first = context.observations[1]
                    .peer_output
                    .as_ref()
                    .ok_or("ny_vessel_missing_peer_output")?;
                if &context.console_copy[..context.console_copy_length] != peer_bytes(first) {
                    return Err("ny_vessel_console_commit_changed");
                }
            }
            // A rejected write may not overwrite the previous console copy.
            let committed =
                context.deliveries_published - prior_deliveries - usize::from(mode.write_failed());
            let last_write = gate_phase::peer_console_write(committed as u8);
            let expected = last_write
                .text(&mode)
                .ok_or("ny_vessel_missing_peer_text")?;
            let actual = &context.console_copy[..context.console_copy_length];
            if committed == 2
                && let Some(accepted) = mode.short_write()
            {
                let attempted = context.observations[3]
                    .peer_output
                    .as_ref()
                    .ok_or("ny_vessel_missing_peer_output")?;
                if !last_write.accepts_text(&mode, expected, peer_bytes(attempted))
                    || peer_bytes(attempted).get(..accepted) != Some(actual)
                {
                    return Err("ny_vessel_short_write_prefix_invalid");
                }
            } else if !last_write.accepts_text(&mode, expected, actual) {
                return Err("ny_vessel_peer_message_invalid");
            }
        }
        // The failing run's last message is the runtime's. It is required to
        // have been recognised and to be the length the body copy measured,
        // not to be any particular prose.
        vessel_mode::failing => {
            if !context.failure_message_recognised
                || context.failure_message_length == 0
                || context.failure_message_length > failure_message_capacity
                || context.console_copy_length != context.failure_message_length
            {
                return Err("ny_vessel_failure_message_invalid");
            }
        }
    }
    validate_observations(mode, &context.observations[..retained])?;
    if mode.uses_links() {
        let ledger = context
            .channel
            .as_ref()
            .ok_or("ny_vessel_missing_ledger")?
            .decisions();
        let authority = mode.authority()?;
        // A withdrawn right fails before actor policy. Only the unattended
        // send should have a refusal in the actor ledger. Both consume a
        // sequence, so the revoked channel has actor entries 1, 2 and 4.
        let reached_actor = mode
            .phases()
            .iter()
            .filter(|phase| !(mode == vessel_mode::revoked && **phase == gate_phase::send_refused));
        let expected = reached_actor.clone().count();
        if ledger.written() != expected as u64
            || ledger.dropped() != 0
            || ledger.held().count() != expected
        {
            return Err("ny_vessel_incomplete_ledger");
        }
        for (phase, entry) in reached_actor.zip(ledger.held()) {
            let op = phase
                .operation()
                .ok_or("ny_vessel_missing_ledger_operation")?;
            let right = op
                .required_right()
                .ok_or("ny_vessel_missing_ledger_right")?;
            // A service may refuse a declaration or a purpose after attendance
            // allows the request. Only the unattended send fails at the actor check.
            if entry.sequence != phase.sequence(mode).ok_or("ny_vessel_missing_sequence")?
                || entry.operation != op.raw()
                || entry.who != authority.who()
                || entry.cost != authority.cost_of(right)
                || entry.allowed != (*phase != gate_phase::send_refused)
            {
                return Err("ny_vessel_wrong_actor_decision");
            }
        }
    }

    match mode {
        // The drawing run leaves no console text behind to compare: what it
        // produced went into a patch, and the patch was checked as it was
        // answered.
        #[cfg(feature = "ny_planned_peer_test")]
        vessel_mode::planning => {}
        vessel_mode::console
        | vessel_mode::drawing
        | vessel_mode::linking
        | vessel_mode::unattended
        | vessel_mode::revoked => {}
        vessel_mode::speaking => {
            // The vessel composed its message in the region this fixture
            // installed, so the bytes are still there to be compared against
            // what the rite carried. A vessel that had sent something it did
            // not compose fails here.
            if !region_holds_message(arena_alias) {
                return Err("ny_vessel_region_message_absent");
            }
            // The answer is in the region too, and it contains the line this
            // fixture delivered -- which the vessel's image does not and
            // cannot contain. That is the claim, stated as bytes in a page
            // rather than as a count the vessel reported.
            if !region_contains(arena_alias, expected_third_text) {
                return Err("ny_vessel_region_answer_absent");
            }
            // And the quoted message is not there. A literal needs no
            // allocation, so finding it in the region would mean the vessel
            // composed where it was expected to quote, and `from_region` in
            // the transcript would be wrong.
            if region_contains(arena_alias, expected_second_text) {
                return Err("ny_vessel_region_quoted_text_present");
            }
        }
        // The peer never allocates, so its region must still be untouched.
        // A peer that had somehow reached Ny would show up here.
        vessel_mode::peering(_) => {
            if !region_is_untouched(arena_alias) {
                return Err("ny_vessel_peer_region_not_untouched");
            }
        }
        // The failing run exhausted the region by concatenating, so its first
        // allocation is still at the base. Without this the run could have
        // failed for some other reason entirely and still looked the same.
        vessel_mode::failing => {
            if !region_starts_with(arena_alias, expected_exhausted_region_prefix) {
                return Err("ny_vessel_region_was_not_exhausted_by_ny");
            }
        }
    }

    Ok(())
}

fn execute_task(
    context: &mut vessel_context,
    space: &task_space,
    task: task_identity,
    kernel_cr3: u64,
    entry: u64,
    // `wipe_privilege_stack` zeroes the one static transition stack, which is
    // sound for a run entered from the bootstrap stack and ruinous for a
    // nested one: the parked task's saved frame and this dispatch's own return
    // addresses are on it. A nested entry therefore does not wipe, and nothing
    // is left unscrubbed -- the second task's transition stack is its own
    // lease and is cleared when that lease is released.
    wipe_transition_stack: bool,
) -> Result<(), &'static str> {
    // SAFETY: This single-BSP feature exclusively owns both continuation cells.
    let saved_stack_clear = unsafe { ptr::read_volatile(ptr::addr_of!(saved_kernel_stack)) == 0 };
    // SAFETY: The same exclusive interval protects the saved TS cell.
    let saved_task_switched_clear =
        unsafe { ptr::read_volatile(ptr::addr_of!(saved_task_switched)) == 0 };
    // SAFETY: IF is clear, NMI is masked, and no privilege transition can race
    // this read of the packed TSS RSP0 field.
    let transition_stack_top = unsafe { descriptors::selected_privilege_stack_top() };
    if context.current_task.is_some()
        || context.mailbox_alias == 0
        || context.channel.is_none()
        || Some(context.phase) != context.mode.phases().first().copied()
        || !active_context.load(Ordering::Acquire).is_null()
        || space.payload_length == 0
        || !saved_stack_clear
        || !saved_task_switched_clear
        || transition_stack_top == 0
        || transition_stack_top & 0x0f != 0
    {
        return Err("ny_vessel_task_entry_state_invalid");
    }

    context
        .tasks
        .start(task)
        .map_err(|_| "ny_vessel_task_start_failed")?;
    context.current_task = Some(task);
    context.active_root = space
        .root
        .root_address()
        .map_err(|_| "ny_vessel_task_root_extent_missing")?;
    if context.active_root != context.admitted_root
        || context.links.is_null() == context.mode.uses_links()
    {
        return Err("ny_vessel_admission_mismatch");
    }
    context.transition_stack_top = transition_stack_top;

    let original_task_switched = paging::read_cr0() & cr0_task_switched;
    // SAFETY: The bootstrap processor is the only writer and the gate cannot
    // run until after context publication and IRETQ.
    unsafe {
        ptr::write_volatile(
            ptr::addr_of_mut!(saved_task_switched),
            original_task_switched,
        )
    };
    // SAFETY: The root has exactly three validated mappings and borrows the
    // live kernel branch; maskable interrupts and NMI remain excluded.
    unsafe { space.root.activate() }.map_err(|_| "ny_vessel_root_activation_failed")?;
    let context_pointer = ptr::from_mut(context);
    if active_context
        .compare_exchange(
            ptr::null_mut(),
            context_pointer,
            Ordering::Release,
            Ordering::Relaxed,
        )
        .is_err()
    {
        // SAFETY: User entry did not occur, so restoring the original root is
        // immediate and cannot race another execution context.
        unsafe { paging::write_cr3(kernel_cr3) };
        return Err("ny_vessel_context_publication_failed");
    }

    #[cfg(feature = "ny_console_fp_loader_test")]
    {
        // SAFETY: Only this nonnested console profile reaches the FP entry.
        // IF and NMI are masked. The published owner remains resident in the
        // borrowed kernel branch. No gate can run until the following IRETQ.
        let cpu = unsafe { &mut (*context_pointer).cpu };
        if let Err(reason) = unsafe { cpu.prepare() } {
            fail(reason);
        }
        if !cpu
            .task_image(0)
            .is_some_and(|image| image.is_initial_clean())
            || !unsafe { cpu.restore_task(0) }
        {
            fail("console_loader_initial_cpu_restore");
        }
    }

    // SAFETY: Task identity, root, selectors, the vessel's own mailbox page,
    // TSS RSP0, and the feature-local gate were validated before this one BSP
    // enters CPL3.
    let status = unsafe {
        x86_64_enter_ny_vessel_task(
            entry,
            space.layout.stack_top(space.stack_address),
            u64::from(descriptors::user_data_selector),
            u64::from(descriptors::user_code_selector),
            ptr::addr_of_mut!(saved_kernel_stack),
        )
    };

    active_context.store(ptr::null_mut(), Ordering::Release);
    let task_switched_restored = paging::read_cr0() & cr0_task_switched == original_task_switched;
    // SAFETY: The nonlocal completion restored the original Rust stack. The
    // exact kernel root must be active before withdrawing any owned mapping.
    unsafe { paging::write_cr3(kernel_cr3) };
    let kernel_root_restored = paging::read_cr3() == kernel_cr3;
    context.current_task = None;
    context.mailbox_alias = 0;
    context.active_root = 0;
    let transition_stack_wiped = !wipe_transition_stack || descriptors::wipe_privilege_stack();
    context.transition_stack_top = 0;
    // SAFETY: Completion consumed both single-use continuation values.
    unsafe {
        ptr::write_volatile(ptr::addr_of_mut!(saved_kernel_stack), 0);
        ptr::write_volatile(ptr::addr_of_mut!(saved_task_switched), 0);
    }
    compiler_fence(Ordering::SeqCst);
    if status != status_completed
        || !task_switched_restored
        || !kernel_root_restored
        || !transition_stack_wiped
        || gate_active.load(Ordering::Acquire)
    {
        return Err("ny_vessel_task_completion_restore_failed");
    }
    Ok(())
}

fn release_task_space(
    allocator: &mut frame_allocator<'_>,
    circles: &mut circle_table,
    circle: circle_id,
    space: &mut task_space,
) -> Result<(), &'static str> {
    let mut code = space
        .root
        .unmap_owned(allocator, code_address)
        .map_err(|_| "ny_vessel_code_mapping_withdrawal_failed")?;
    let mut writable = space
        .root
        .unmap_owned(allocator, space.layout.writable_address())
        .map_err(|_| "ny_vessel_writable_mapping_withdrawal_failed")?;
    let mut stack = space
        .root
        .unmap_owned(allocator, space.stack_address)
        .map_err(|_| "ny_vessel_stack_mapping_withdrawal_failed")?;
    // SAFETY: The root is inactive, owns no mappings, and its table frames are
    // exclusive to this allocator-authorized address-space object.
    unsafe {
        space
            .root
            .destroy(allocator, |range| memory::clear_and_verify(range))
    }
    .map_err(|_| "ny_vessel_address_space_destroy_failed")?;
    // SAFETY: Unmapping returned three exclusive, unbound data leases. The
    // region is cleared with everything else, so the message the vessel
    // composed does not outlive the proof.
    unsafe { allocator.release_with(&mut code, |range| memory::clear_and_verify(range)) }
        .map_err(|_| "ny_vessel_code_frame_release_failed")?;
    // SAFETY: The writable extent's lease is inactive and exclusively held.
    unsafe { allocator.release_with(&mut writable, |range| memory::clear_and_verify(range)) }
        .map_err(|_| "ny_vessel_writable_frame_release_failed")?;
    // SAFETY: The stack lease is inactive and exclusively held.
    unsafe { allocator.release_with(&mut stack, |range| memory::clear_and_verify(range)) }
        .map_err(|_| "ny_vessel_stack_frame_release_failed")?;
    space.code_page = 0;
    space.writable_base = 0;
    space.stack_page = 0;
    circles
        .detach_children(circle, circle_child_kind::mapping, circle_mapping_capacity)
        .map_err(|_| "ny_vessel_mapping_detachment_failed")?;
    circles
        .detach_child(circle, circle_child_kind::address_space)
        .map_err(|_| "ny_vessel_root_detachment_failed")?;
    Ok(())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn x86_64_ny_vessel_gate_dispatch(frame: *mut rite_gate_frame) {
    if frame.is_null()
        || !(frame as usize).is_multiple_of(mem::align_of::<u64>())
        || gate_active
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
    {
        fail("ny_vessel_gate_reentry_or_frame_invalid");
    }
    let context_pointer = active_context.load(Ordering::Acquire);
    if context_pointer.is_null() {
        fail("ny_vessel_gate_without_active_context");
    }
    // SAFETY: Publication names the unique live kernel-stack context. IF is
    // clear, NMI is masked, and the latch provides exclusive mutable access.
    let context = unsafe { &mut *context_pointer };
    // SAFETY: The latch grants sole access to this task's published image.
    // Install clean handler state before inspecting the frame or payload.
    #[cfg(feature = "ny_console_fp_loader_test")]
    if !unsafe { context.cpu.save_current(0) } {
        fail("console_loader_cpu_capture");
    }
    // SAFETY: Assembly supplies exactly 22 naturally aligned qwords whose
    // lifetime covers this dispatch.
    let frame = unsafe { &mut *frame };
    if context.mode == vessel_mode::console {
        // This is a choice between two inspected return sites. The full frame,
        // trace, operation and payload checks below still apply to each call.
        context.phase = if frame.instruction_pointer == context.header.exit_return {
            gate_phase::task_exit
        } else {
            gate_phase::application_write
        };
    }
    if !valid_gate_frame(context, frame) {
        fail("ny_vessel_gate_frame_validation_failed");
    }

    let reply_copies_before = context.reply_copy_count;
    match dispatch_gate(context) {
        Ok(gate_action::return_to_user(reply)) => {
            // SAFETY: The active task space retains exclusive ownership of its
            // live identity-mapped mailbox alias through this gate dispatch.
            if unsafe { write_reply(context.mailbox_alias, reply) }.is_err() {
                fail("ny_vessel_reply_copy_failed");
            }
            context.reply_copy_count += 1;
        }
        Ok(gate_action::return_published) => {
            if context.reply_copy_count != reply_copies_before + 1 {
                fail("ny_vessel_published_reply_not_counted");
            }
        }
        Ok(gate_action::complete) => {
            context.terminal_reply_copied = context.reply_copy_count != reply_copies_before;
            if context.terminal_reply_copied {
                fail("ny_vessel_terminal_reply_was_copied");
            }
            // SAFETY: Both values were written once immediately before IRETQ
            // and remain private until this exact terminal completion.
            let saved_stack = unsafe { ptr::read_volatile(ptr::addr_of!(saved_kernel_stack)) };
            // SAFETY: The same single-BSP publication contract protects TS.
            let original_task_switched =
                unsafe { ptr::read_volatile(ptr::addr_of!(saved_task_switched)) };
            // SAFETY: The final gate already captured the only user. No
            // further return can access its state. Finish verifies the
            // bootstrap image, control registers and volatile image wipe.
            #[cfg(feature = "ny_console_fp_loader_test")]
            if !unsafe { context.cpu.finish() } {
                fail("console_loader_cpu_finish");
            }
            let expected_ts = if cfg!(feature = "ny_console_fp_loader_test") {
                original_task_switched
            } else {
                cr0_task_switched
            };
            if saved_stack == 0
                || saved_stack & (mem::align_of::<u64>() as u64 - 1) != 0
                || !matches!(original_task_switched, 0 | cr0_task_switched)
                || paging::read_cr0() & cr0_task_switched != expected_ts
            {
                fail("ny_vessel_completion_continuation_invalid");
            }
            gate_active.store(false, Ordering::Release);
            active_context.store(ptr::null_mut(), Ordering::Release);
            // SAFETY: The terminal task is exited and its success reply was not
            // copied. This single-use trampoline abandons the user/TSS frames,
            // restores CR0.TS, and resumes the saved kernel stack.
            unsafe {
                x86_64_resume_ny_vessel_task(status_completed, saved_stack, original_task_switched)
            }
        }
        Err(reason) => fail(reason),
    }
    // SAFETY: Only a nonterminal gate reaches this point. All remaining
    // kernel instructions through IRETQ use general registers alone.
    #[cfg(feature = "ny_console_fp_loader_test")]
    if !unsafe { context.cpu.restore_task(0) } {
        fail("console_loader_cpu_resume");
    }
    compiler_fence(Ordering::SeqCst);
    gate_active.store(false, Ordering::Release);
}

enum gate_action {
    return_to_user(rite_reply),
    /// The reply is already in the mailbox. A delivery is staged and published
    /// where it is built, because its body has to be in place before the rite
    /// is settled and its validity marker after; writing a second reply over
    /// it here would destroy both.
    return_published,
    complete,
}

/// What `complete_admitted` did with the reply it is handing back.
enum rite_outcome {
    reply,
    published_reply,
    terminal,
}

fn valid_gate_frame(context: &vessel_context, frame: &rite_gate_frame) -> bool {
    let Some(task) = context.current_task else {
        return false;
    };
    let Ok(snapshot) = context.tasks.snapshot(task) else {
        return false;
    };
    let Some(frame_end) = (frame as *const rite_gate_frame as usize as u64)
        .checked_add(mem::size_of::<rite_gate_frame>() as u64)
    else {
        return false;
    };
    // SAFETY: IF is clear and NMI remains masked for this single-BSP proof.
    let selected_stack_top = unsafe { descriptors::selected_privilege_stack_top() };
    let bounds = snapshot.bounds();
    snapshot.identity() == task
        && snapshot.state() == task_state::running
        && frame.vector == rite_gate_vector
        && frame.error_code == 0
        && frame.code_segment == u64::from(descriptors::user_code_selector)
        && frame.stack_segment == u64::from(descriptors::user_data_selector)
        && frame.flags == sanitized_flags
        && bounds.contains_code(frame.instruction_pointer)
        && expected_gate_instruction_pointer(context) == Some(frame.instruction_pointer)
        && bounds.contains_stack_pointer(frame.stack_pointer)
        && frame.accumulator == 0
        && frame.base == 0
        && frame.counter == 0
        && frame.data == 0
        && frame.frame_pointer == 0
        && frame.source_index == 0
        && frame.destination_index == 0
        && frame.register_8 == 0
        && frame.register_9 == 0
        && frame.register_10 == 0
        && frame.register_11 == 0
        && frame.register_12 == 0
        && frame.register_13 == 0
        && frame.register_14 == 0
        && frame.register_15 == context.header.mailbox_address()
        && context.mailbox_alias != 0
        && context.mailbox_alias & (page_size - 1) == 0
        && context
            .mailbox_alias
            .checked_add(page_size)
            .is_some_and(|end| end <= memory::address_limit)
        && context.active_root != 0
        && context.active_root == context.admitted_root
        && context.links.is_null() != context.mode.uses_links()
        && paging::entry_address(paging::read_cr3()) == context.active_root
        && context.transition_stack_top == selected_stack_top
        && frame_end == selected_stack_top
        && maskable_interrupts_are_disabled()
}

/// The vessel's own resume address for the submission in flight, as the build
/// stage stated it. A gate taken from anywhere else in the image is a vessel
/// that is not doing what was inspected.
fn expected_gate_instruction_pointer(context: &vessel_context) -> Option<u64> {
    match context.phase {
        gate_phase::port_declare_refused | gate_phase::port_declare => {
            Some(context.header.declare_return)
        }
        gate_phase::endpoint_send | gate_phase::send_refused => Some(context.header.send_return),
        gate_phase::purpose_refused | gate_phase::endpoint_receive => {
            Some(context.header.receive_return)
        }
        // All three writes come from the one stub, so they resume at its
        // single return address; the read has its own stub and the entry's
        // own exit resumes at a third address.
        // The failure write goes through the same stub as the others, so it
        // resumes at the same address. That is the point of routing it there
        // rather than open-coding a second submission in the binding.
        gate_phase::first_console_write
        | gate_phase::second_console_write
        | gate_phase::third_console_write
        | gate_phase::failure_console_write
        | gate_phase::peer_console_write(_)
        | gate_phase::application_write => Some(context.header.console_return),
        gate_phase::input_read(_) => Some(context.header.input_return),
        gate_phase::processor_yield => Some(context.header.yield_return),
        gate_phase::task_exit => Some(context.header.exit_return),
        gate_phase::display_fill => Some(context.header.fill_return),
        gate_phase::idle => None,
    }
}

fn dispatch_gate(context: &mut vessel_context) -> Result<gate_action, &'static str> {
    let phase = context.phase;
    let mode = context.mode;
    let index = if mode == vessel_mode::console {
        // Reserve a slot for exit. Refuse an excess write before copying it.
        if context.observation_count >= max_call_count
            || (phase != gate_phase::task_exit && context.observation_count == max_call_count - 1)
        {
            return Err("console_vessel_write_limit");
        }
        context.observation_count
    } else {
        phase.index(mode).ok_or("ny_vessel_gate_idle_phase")?
    };
    if context.observation_count != index {
        return Err("ny_vessel_observation_order_invalid");
    }
    // SAFETY: The active task space retains exclusive ownership of its live,
    // identity-mapped mailbox alias through this gate dispatch.
    let call = unsafe { read_call(context.mailbox_alias) }?;
    validate_vessel_call(mode, phase, &call)?;

    let before_copies = context.body_copy_count;
    let mut observation = vessel_observation::empty();
    let completion = {
        let channel = context
            .channel
            .as_mut()
            .ok_or("ny_vessel_channel_not_live")?;
        observation.grant = channel.granted_rights();
        let decision = channel
            .assess(
                &context.tasks,
                context.current_task.ok_or("ny_vessel_task_missing")?,
                call,
            )
            .map_err(|_| "ny_vessel_assessment_failed")?;
        match decision {
            decision if mode.uses_links() && phase != gate_phase::task_exit => {
                // SAFETY: run_once holds this launch's exclusive link state until
                // the gate is inactive. Linking never dispatches a peer.
                let links = unsafe { context.links.as_mut() }.ok_or("ny_vessel_no_link_session")?;
                if !link_reply_fits(context.mailbox_alias) {
                    return Err("ny_vessel_link_reply_out_of_bounds");
                }
                let reply = match decision {
                    rite_decision::rejected(reply) => {
                        // Refusal for either reason must precede the copy.
                        // The ledger distinguishes the two cases on return.
                        if phase != gate_phase::send_refused || links.depth()? != 0 {
                            return Err("ny_vessel_unexpected_link_rejection");
                        }
                        observation.depth = links.depth()?;
                        validate_reply(mode, index, phase, reply)?;
                        // SAFETY: Preflight covers this exclusive stopped mailbox.
                        unsafe { publish_link_reply(context.mailbox_alias, reply, &[]) };
                        reply
                    }
                    rite_decision::admitted(admission) => {
                        if phase == gate_phase::send_refused {
                            return Err("ny_vessel_forbidden_send_admitted");
                        }
                        // SAFETY: The gate holds the task's exclusive mailbox mapping.
                        unsafe {
                            copy_admitted_body(
                                context.mailbox_alias,
                                context.header.mailbox_address(),
                                admission.payload_size(),
                                &mut context.scratch,
                                &mut context.body_copy_count,
                                &mut context.body_bytes_copied,
                            )
                        }?;
                        let result = links.perform(
                            &context.tasks,
                            admission.vessel(),
                            admission.operation(),
                            &context.scratch[..admission.payload_size() as usize],
                        );
                        if !clear_and_verify_bytes(&mut context.scratch) {
                            return Err("ny_vessel_link_scratch_not_cleared");
                        }
                        let mut result = result?;
                        let body = result
                            .bytes
                            .get(..result.length)
                            .ok_or("ny_vessel_link_result_too_large")?;
                        if result.status != phase.expected_status(&mode)
                            || (phase == gate_phase::endpoint_receive && body != link_message)
                        {
                            return Err("ny_vessel_link_result_invalid");
                        }
                        let reply = match (result.status, phase) {
                            (rite_status::denied, _) => {
                                admission.reject_after_revalidation(&context.tasks, result.status)
                            }
                            (rite_status::ok, gate_phase::port_declare) => {
                                admission.finish_port_declared(&mut context.tasks, |_, _| {})
                            }
                            (rite_status::ok, gate_phase::endpoint_send) => {
                                admission.finish_ok(&mut context.tasks, |_, _| {})
                            }
                            (rite_status::ok, gate_phase::endpoint_receive) => admission
                                .finish_purposed_delivery(
                                    &mut context.tasks,
                                    result.length as u32,
                                    |_, _| {},
                                ),
                            _ => return Err("ny_vessel_link_completion_invalid"),
                        }
                        .map_err(|_| "ny_vessel_link_completion_failed")?;
                        validate_reply(mode, index, phase, reply)?;
                        if reply.payload_size as usize != result.length {
                            return Err("ny_vessel_link_wrong_reply_size");
                        }
                        observation.depth = result.depth;
                        observation.purpose = result.purpose;
                        // SAFETY: The entire result was preflighted before performing
                        // the operation. No other task can observe a partial reply.
                        unsafe { publish_link_reply(context.mailbox_alias, reply, body) };
                        if !clear_and_verify_bytes(&mut result.bytes) {
                            return Err("ny_vessel_link_reply_not_cleared");
                        }
                        reply
                    }
                };
                (reply, rite_outcome::published_reply)
            }
            rite_decision::rejected(_) => return Err("ny_vessel_call_rejected"),
            rite_decision::admitted(admission) => complete_admitted(
                mode,
                phase,
                admission,
                &mut context.tasks,
                // SAFETY: `run_once` owns the console for this whole run and
                // the gate admits one dispatch at a time, so this is the only
                // live reference while the commit runs.
                unsafe { &mut *context.screen },
                context.mailbox_alias,
                context.header.mailbox_address(),
                &mut context.scratch,
                &mut observation.peer_output,
                &mut context.console_copy,
                &mut context.console_copy_length,
                &mut context.body_copy_count,
                &mut context.body_bytes_copied,
                &mut context.console_bytes_committed,
                &mut context.deliveries_published,
                &mut context.failure_message_length,
                &mut context.failure_message_recognised,
                context.kernel_root,
                &mut context.exit_code,
                &mut context.fill_pixels_matched,
            )?,
        }
    };
    let (reply, outcome) = completion;
    if context.body_copy_count != before_copies + usize::from(phase != gate_phase::send_refused)
        || !scratch_is_zero(&context.scratch)
    {
        return Err("ny_vessel_body_copy_order_invalid");
    }
    validate_reply(mode, index, phase, reply)?;

    // The guest cannot change its own grant. At this supervisor boundary
    // the declaration has settled and no new guest call can race us.
    let channel = context
        .channel
        .as_mut()
        .ok_or("ny_vessel_channel_not_live")?;
    observation.remaining = if mode == vessel_mode::revoked && phase == gate_phase::port_declare {
        channel
            .revoke_rights(
                &context.tasks,
                context.current_task.ok_or("ny_vessel_task_missing")?,
                rite_rights::endpoint_send,
            )
            .map_err(|_| "ny_vessel_withdrawal_failed")?
    } else {
        channel.granted_rights()
    };
    observation.sequence = reply.sequence;
    observation.status = reply.status;
    observation.bytes = if phase == gate_phase::application_write {
        // Serial is a record stream. Keep all guest bytes inside a hex field,
        // including newlines, so they cannot introduce a supervisor event.
        let mut serial = serial_port::com1();
        let bytes = &context.console_copy[..context.console_copy_length];
        let _ = write!(
            serial,
            r#"{{"schema":1,"event":"kernel.console_vessel.write","level":"info","sequence":{},"bytes":{},"hex":""#,
            reply.sequence,
            bytes.len()
        );
        for byte in bytes {
            let _ = write!(serial, "{byte:02x}");
        }
        let _ = writeln!(serial, r#""}}"#);
        call.payload_size
    } else {
        reply.payload_size
    };
    context.observations[index] = observation;
    context.observation_count += 1;

    #[cfg(feature = "ny_selectable_peer_test")]
    if phase == gate_phase::peer_console_write(1)
        && let vessel_mode::peering(Some(frame)) = &mode
        && frame.stream_history().is_some()
        && resume_stream(context)?
    {
        // The current read and write have been checked, reported and
        // retired. Only the next input may start another pair.
        context.phase = gate_phase::input_read(1);
        return Ok(gate_action::return_to_user(reply));
    }

    #[cfg(feature = "ny_filter_peer_test")]
    if phase == gate_phase::peer_console_write(1) {
        resume_filter(context)?;
    }

    #[cfg(feature = "ny_selectable_peer_test")]
    if phase == gate_phase::peer_console_write(2)
        && let Some(accepted) = mode.short_write()
    {
        // Keep the ordinary empty OK envelope. Only after the console has
        // committed and the reply is checked may the private binding see
        // the actual length. The next read verifies the returned DWORD.
        let attempt = context.observations[3]
            .peer_output
            .ok_or("ny_vessel_missing_peer_output")?;
        if context.console_copy_length != accepted
            || attempt.as_bytes().get(..accepted) != Some(&context.console_copy[..accepted])
        {
            return Err("ny_vessel_short_write_prefix_invalid");
        }
        resume_filter(context)?;
        let tag = match context.mode {
            vessel_mode::peering(Some(frame)) if frame.delivery_count() == 3 => 0x200,
            _ => 0x100,
        };
        publish_filter_state(context, tag | accepted as u64)?;
    }
    #[cfg(feature = "ny_selectable_peer_test")]
    if phase == gate_phase::peer_console_write(3) {
        // Remove the short tag before the ordinary final acknowledgment.
        publish_filter_state(context, context.mode.cell_value())?;
    }

    // The yield is where a second task gets the processor. It happens here
    // rather than inside the completion because this is the only place the
    // parked vessel's whole context -- and so its peer -- is in hand.
    if phase == gate_phase::processor_yield && !context.peer.is_null() {
        run_peer_while_parked(context)?;
    }

    if let rite_outcome::terminal = outcome {
        if phase != gate_phase::task_exit
            || context
                .tasks
                .snapshot(context.current_task.ok_or("ny_vessel_task_missing")?)
                .map_err(|_| "ny_vessel_terminal_snapshot_failed")?
                .state()
                != task_state::exited
        {
            return Err("ny_vessel_terminal_state_invalid");
        }
        context.phase = gate_phase::idle;
        return Ok(gate_action::complete);
    }
    // A live response can extend the phase list after either prompt.
    // A console run has no next phase: it ends at its own exit.
    if mode != vessel_mode::console {
        context.phase = phase
            .next(context.mode)
            .ok_or("ny_vessel_phase_advanced_past_terminal")?;
    }
    match outcome {
        rite_outcome::reply => Ok(gate_action::return_to_user(reply)),
        rite_outcome::published_reply => {
            context.reply_copy_count += 1;
            Ok(gate_action::return_published)
        }
        rite_outcome::terminal => Err("ny_vessel_terminal_outcome_unreachable"),
    }
}

#[allow(clippy::too_many_arguments)]
fn complete_admitted(
    mode: vessel_mode,
    phase: gate_phase,
    admission: rite_admission<'_>,
    tasks: &mut task_table,
    screen: &mut screen_console,
    mailbox: u64,
    mailbox_address: u64,
    scratch: &mut rite_scratch,
    peer_output: &mut Option<peer_text>,
    console_copy: &mut [u8; console_capacity],
    console_copy_length: &mut usize,
    body_copy_count: &mut usize,
    body_bytes_copied: &mut usize,
    console_bytes_committed: &mut usize,
    deliveries_published: &mut usize,
    failure_message_length: &mut usize,
    failure_message_recognised: &mut bool,
    kernel_root: u64,
    exit_code: &mut Option<i32>,
    fill_pixels_matched: &mut bool,
) -> Result<(rite_reply, rite_outcome), &'static str> {
    let vessel = admission.vessel();
    match phase {
        gate_phase::idle => Err("ny_vessel_unexpected_admission"),
        gate_phase::port_declare_refused
        | gate_phase::port_declare
        | gate_phase::endpoint_send
        | gate_phase::send_refused
        | gate_phase::purpose_refused
        | gate_phase::endpoint_receive => Err("ny_vessel_link_without_session"),
        gate_phase::display_fill => {
            // SAFETY: `mailbox` is the active task space's exclusively owned,
            // identity-mapped alias for the vessel's mailbox page.
            unsafe {
                copy_admitted_body(
                    mailbox,
                    mailbox_address,
                    admission.payload_size(),
                    scratch,
                    body_copy_count,
                    body_bytes_copied,
                )
            }?;
            let patch = decode_display_patch(scratch);
            let pixels = display_patch_pixels(scratch, admission.payload_size())?;
            // The geometry is required to be the rectangle Ny asked for, and
            // the stride to be the one the rectangle implies: a patch whose
            // row_bytes disagreed with its width would read correctly here and
            // tear on a real surface.
            if !patch.has_supported_body()
                || patch.x() != fill_x
                || patch.y() != fill_y
                || patch.width() != fill_width
                || patch.height() != fill_height
                || patch.row_bytes() != fill_width * 3
                || pixels.len() != fill_body_bytes
            {
                return Err("ny_vessel_patch_geometry_invalid");
            }
            // Every pixel, not the first one. A fill loop that wrote the
            // colour once and left the rest of the body as it found it would
            // pass any check of the leading bytes, and the mailbox is reused
            // between calls, so what it left behind would be a previous rite's
            // text rather than anything obviously wrong.
            //
            // The order is asserted too, by comparing against the colour's
            // bytes most significant first: a stub that packed them the other
            // way would draw blue for red, which no count of correct bytes
            // would notice.
            let expected = [
                (fill_colour >> 16) as u8,
                (fill_colour >> 8) as u8,
                fill_colour as u8,
            ];
            let matched = pixels
                .chunks_exact(3)
                .all(|pixel| pixel == expected.as_slice());
            // The pixels live in the scratch, so the verdict has to be taken
            // before it is cleared -- and it must be cleared before answering,
            // because the next rite's body copy refuses to run over a scratch
            // that still holds the last one.
            if !clear_and_verify_bytes(scratch) {
                return Err("ny_vessel_patch_scratch_clear_failed");
            }
            *fill_pixels_matched = matched;
            if !matched {
                return Err("ny_vessel_patch_pixels_invalid");
            }
            let reply = admission
                .finish_ok(tasks, |_, exact_vessel| {
                    if exact_vessel != vessel {
                        fail("ny_vessel_patch_identity_changed");
                    }
                })
                .map_err(|_| "ny_vessel_patch_completion_failed")?;
            Ok((reply, rite_outcome::reply))
        }
        gate_phase::first_console_write
        | gate_phase::second_console_write
        | gate_phase::third_console_write
        | gate_phase::failure_console_write
        | gate_phase::application_write
        | gate_phase::peer_console_write(_) => {
            // SAFETY: `mailbox` is the active task space's exclusively owned,
            // identity-mapped alias for the vessel's mailbox page.
            unsafe {
                copy_admitted_body(
                    mailbox,
                    mailbox_address,
                    admission.payload_size(),
                    scratch,
                    body_copy_count,
                    body_bytes_copied,
                )
            }?;
            let length = usize::try_from(admission.payload_size())
                .map_err(|_| "ny_vessel_console_length_invalid")?;
            let text = core::str::from_utf8(&scratch[..length])
                .map_err(|_| "ny_vessel_console_utf8_invalid")?;
            // Only applications may supply their own NUL-free UTF-8, including
            // line breaks. The fixed fixtures still require printable ASCII,
            // must match the expected bytes, and the filter must preserve the
            // length. The runtime's failure message is upstream's prose.
            let valid_text = if phase == gate_phase::application_write {
                !text.as_bytes().contains(&0)
            } else {
                text.bytes().all(|byte| (b' '..=b'~').contains(&byte))
            };
            if !valid_text || length > console_copy.len() {
                return Err("ny_vessel_console_body_invalid");
            }
            match phase.text(&mode) {
                Some(expected) => {
                    if !phase.accepts_text(&mode, expected, text.as_bytes()) {
                        return Err("ny_vessel_console_body_invalid");
                    }
                }
                None if phase == gate_phase::application_write => {}
                None => {
                    if phase != gate_phase::failure_console_write
                        || length > failure_message_capacity
                        || !contains_subsequence(text.as_bytes(), failure_message_mark)
                    {
                        return Err("ny_vessel_failure_body_invalid");
                    }
                    *failure_message_length = length;
                    *failure_message_recognised = true;
                }
            }
            if matches!(phase, gate_phase::peer_console_write(_))
                && matches!(mode, vessel_mode::peering(Some(_)))
            {
                // Capture the attempted bytes before clearing scratch, including
                // a rejected write that must leave the console copy untouched.
                #[cfg(feature = "ny_filter_peer_test")]
                let output = peer_text::from_bytes(text.as_bytes())?;
                #[cfg(not(feature = "ny_filter_peer_test"))]
                let output = text.as_bytes()[0];
                *peer_output = Some(output);
            }
            #[cfg(feature = "ny_selectable_peer_test")]
            if phase == gate_phase::peer_console_write(2) && mode.write_failed() {
                // Settle the admitted call without ever entering the commit
                // closure. The binding must see an empty interrupted reply.
                let reply = admission
                    .reject_after_revalidation(tasks, rite_status::interrupted)
                    .map_err(|_| "ny_vessel_console_rejection_failed")?;
                if !clear_and_verify_bytes(scratch) {
                    return Err("ny_vessel_console_scratch_clear_failed");
                }
                return Ok((reply, rite_outcome::reply));
            }
            // Validation and copy accounting cover the whole attempt. The
            // console and its byte ledger receive only the accepted prefix.
            let text = match (phase, mode.short_write()) {
                (gate_phase::peer_console_write(2), Some(count))
                    if (1..length).contains(&count) =>
                {
                    &text[..count]
                }
                (gate_phase::peer_console_write(2), Some(_)) => {
                    return Err("ny_vessel_short_write_length_invalid");
                }
                _ => text,
            };
            let length = text.len();
            let reply = admission
                .finish_ok(tasks, |_, exact_vessel| {
                    if exact_vessel != vessel {
                        fail("ny_vessel_console_identity_changed");
                    }
                    console_copy[..length].copy_from_slice(text.as_bytes());
                    *console_copy_length = length;
                    if screen.write_str(text).is_err() {
                        fail("ny_vessel_console_commit_failed");
                    }
                    // Accumulated across all writes, so the total states what
                    // the vessel actually committed rather than its last call.
                    *console_bytes_committed += length;
                })
                .map_err(|_| "ny_vessel_console_completion_failed")?;
            if !clear_and_verify_bytes(scratch) {
                return Err("ny_vessel_console_scratch_clear_failed");
            }
            Ok((reply, rite_outcome::reply))
        }
        // The one rite here whose reply carries a payload. Its body has to be
        // in the mailbox before the rite is settled and its validity marker
        // after, so the staging happens here rather than in the gate: the
        // ordering is part of the delivery, not a detail of returning.
        gate_phase::input_read(sequence) => {
            // SAFETY: `mailbox` is the active task space's exclusively owned,
            // identity-mapped alias for the vessel's mailbox page.
            unsafe {
                copy_admitted_body(
                    mailbox,
                    mailbox_address,
                    admission.payload_size(),
                    scratch,
                    body_copy_count,
                    body_bytes_copied,
                )
            }?;
            // The vessel asked to wait rather than poll. Nothing parks here,
            // because this fixture is the only source of input and its line is
            // ready before the vessel asks; but the request is still the one a
            // vessel would send, and a request that asked to poll, or that
            // sized its reply for something else, is not what was inspected.
            let request = decode_session_input_request(scratch);
            if !request.has_supported_body()
                || !request.wait_if_empty()
                || request.reply_capacity() as usize != session_input_delivery_size
            {
                return Err("ny_vessel_input_request_invalid");
            }
            if !clear_and_verify_bytes(scratch) {
                return Err("ny_vessel_input_scratch_clear_failed");
            }
            let input = match &mode {
                vessel_mode::peering(Some(frame)) => peer_delivery(frame, sequence)
                    .map(peer_bytes)
                    .ok_or("ny_vessel_missing_peer_text")?,
                vessel_mode::speaking if sequence == 1 => expected_delivered_text,
                _ => return Err("ny_vessel_input_mode_invalid"),
            };
            let delivery = rite_session_input_delivery_v1::try_insert_text(
                rite_session_input_origin::human_text,
                mode.prior_input().0 as u64 + u64::from(sequence),
                input,
            )
            .ok_or("ny_vessel_input_delivery_invalid")?;
            let reply = admission
                .session_input_delivery_reply()
                .map_err(|_| "ny_vessel_input_reply_prepare_failed")?;
            let prepared = prepare_session_input_delivery_reply(reply, &delivery)?;
            // SAFETY: Every fallible check is complete, and `mailbox` is the
            // live, page-aligned, exclusively held alias of this vessel's one
            // mailbox page.
            let staged = unsafe { prepared.stage(mailbox) }?;
            let settled = admission
                .finish_session_input_delivery(tasks, || {})
                .map_err(|_| "ny_vessel_input_completion_failed")?;
            if settled != reply {
                return Err("ny_vessel_input_reply_changed");
            }
            // SAFETY: The rite is settled and its body is already in place, so
            // the validity marker is the last store this delivery needs.
            unsafe { staged.publish() };
            *deliveries_published += 1;
            Ok((reply, rite_outcome::published_reply))
        }
        // The one rite whose point is what happens while it is being
        // answered. The vessel's address space is left and resumed around it,
        // which is the part a vessel cannot observe and must survive: Ny holds
        // a pointer the kernel gave it across this call and composes with that
        // pointer afterwards, so the bytes in the region are the evidence.
        gate_phase::processor_yield => {
            // SAFETY: `mailbox` is the active task space's exclusively owned,
            // identity-mapped alias for the vessel's mailbox page. A yield has
            // no body; the copy is still made so every rite accounts for
            // exactly one, and a yield that arrived with a payload would have
            // been refused before this.
            unsafe {
                copy_admitted_body(
                    mailbox,
                    mailbox_address,
                    admission.payload_size(),
                    scratch,
                    body_copy_count,
                    body_bytes_copied,
                )
            }?;
            if !scratch_is_zero(scratch) {
                return Err("ny_vessel_yield_body_present");
            }
            // The departure itself is not performed here. Answering the
            // yield only settles the rite; what leaves the vessel's address
            // space is the second task being entered, and that happens where
            // the parked vessel's whole context is in hand. Counting the round
            // trip here as well would count one departure twice.
            if paging::entry_address(paging::read_cr3()) == kernel_root {
                return Err("ny_vessel_yield_root_invalid");
            }
            let reply = admission
                .finish_ok(tasks, |_, exact_vessel| {
                    if exact_vessel != vessel {
                        fail("ny_vessel_yield_identity_changed");
                    }
                })
                .map_err(|_| "ny_vessel_yield_completion_failed")?;
            Ok((reply, rite_outcome::reply))
        }
        gate_phase::task_exit => {
            // SAFETY: `mailbox` is the active task space's exclusively owned,
            // identity-mapped alias for the vessel's mailbox page.
            unsafe {
                copy_admitted_body(
                    mailbox,
                    mailbox_address,
                    admission.payload_size(),
                    scratch,
                    body_copy_count,
                    body_bytes_copied,
                )
            }?;
            let payload = decode_exit_payload(scratch)?;
            // On the working run the code is Ny's own return value, carried
            // through the vessel's private cell because no register survives a
            // submission. On the failing run Ny never returns, and the code is
            // the one the binding chose when the failure hook reached it.
            if !payload.has_supported_body() || !mode.accepts_exit(payload.code) {
                return Err("ny_vessel_exit_body_invalid");
            }
            let reply = admission
                .finish_ok(tasks, |tasks, exact_vessel| {
                    if exact_vessel != vessel || tasks.exit(exact_vessel).is_err() {
                        fail("ny_vessel_task_exit_commit_failed");
                    }
                })
                .map_err(|_| "ny_vessel_task_exit_completion_failed")?;
            *exit_code = Some(payload.code);
            if !clear_and_verify_bytes(scratch) {
                return Err("ny_vessel_terminal_scratch_clear_failed");
            }
            Ok((reply, rite_outcome::terminal))
        }
    }
}

fn validate_vessel_call(
    mode: vessel_mode,
    phase: gate_phase,
    call: &rite_call,
) -> Result<(), &'static str> {
    let trace = phase.trace_word().ok_or("ny_vessel_trace_missing")?;
    let mut expected = [0u8; 16];
    expected[..8].copy_from_slice(&trace.to_le_bytes());
    expected[8..].copy_from_slice(&trace.to_le_bytes());
    let expected_kind = match phase {
        gate_phase::first_console_write
        | gate_phase::second_console_write
        | gate_phase::third_console_write
        | gate_phase::failure_console_write
        | gate_phase::application_write
        | gate_phase::peer_console_write(_) => rite_payload_kind::utf8_text,
        gate_phase::input_read(_) => rite_payload_kind::session_input_request,
        gate_phase::processor_yield => rite_payload_kind::none,
        gate_phase::task_exit => rite_payload_kind::exit_status,
        gate_phase::display_fill => rite_payload_kind::display_patch,
        gate_phase::port_declare_refused | gate_phase::port_declare => {
            rite_payload_kind::port_declaration
        }
        gate_phase::endpoint_send | gate_phase::send_refused => rite_payload_kind::bonded_value,
        gate_phase::purpose_refused | gate_phase::endpoint_receive => {
            rite_payload_kind::purposed_request
        }
        gate_phase::idle => return Err("ny_vessel_idle_call"),
    };
    // Application writes and runtime failures have bounded variable lengths.
    let expected_size = match phase {
        gate_phase::port_declare_refused | gate_phase::port_declare => {
            Some(declaration_size as u32)
        }
        gate_phase::endpoint_send | gate_phase::send_refused => Some(send_size as u32),
        gate_phase::purpose_refused | gate_phase::endpoint_receive => Some(request_size as u32),
        gate_phase::first_console_write
        | gate_phase::second_console_write
        | gate_phase::third_console_write
        | gate_phase::peer_console_write(_) => Some(
            phase
                .text(&mode)
                .ok_or("ny_vessel_phase_has_no_text")?
                .len() as u32,
        ),
        gate_phase::application_write | gate_phase::failure_console_write => None,
        gate_phase::display_fill => {
            Some((mem::size_of::<rite_display_patch_v1>() + fill_body_bytes) as u32)
        }
        gate_phase::input_read(_) => Some(session_input_request_size as u32),
        gate_phase::processor_yield => Some(0),
        gate_phase::task_exit => Some(mem::size_of::<u64>() as u32),
        gate_phase::idle => return Err("ny_vessel_idle_call"),
    };
    let size_admitted = match expected_size {
        Some(size) => call.payload_size == size && call.payload_limit == size,
        None => {
            call.payload_size == call.payload_limit
                && call.payload_size > 0
                && call.payload_size as usize
                    <= if phase == gate_phase::application_write {
                        console_capacity
                    } else {
                        failure_message_capacity
                    }
        }
    };
    if call.header_size as usize != call_size
        || call.operation != phase.operation().ok_or("ny_vessel_operation_missing")?
        || call.payload_kind != expected_kind
        || call.reserved != 0
        || !size_admitted
        || call.trace_id != id_128::from_bytes(expected)
    {
        return Err("ny_vessel_call_invalid");
    }
    Ok(())
}

fn validate_reply(
    mode: vessel_mode,
    index: usize,
    phase: gate_phase,
    reply: rite_reply,
) -> Result<(), &'static str> {
    let trace = phase.trace_word().ok_or("ny_vessel_trace_missing")?;
    let mut expected = [0u8; 16];
    expected[..8].copy_from_slice(&trace.to_le_bytes());
    expected[8..].copy_from_slice(&trace.to_le_bytes());
    let (expected_kind, expected_payload_size) = match phase {
        gate_phase::port_declare => (rite_payload_kind::port_reference, anomalous_abi::rite_port_reference_v1_size),
        gate_phase::endpoint_receive => (rite_payload_kind::purposed_delivery, link_message.len() as u32),
        gate_phase::port_declare_refused | gate_phase::purpose_refused | gate_phase::endpoint_send | gate_phase::send_refused => (rite_payload_kind::none,0),
        gate_phase::input_read(_) => (
            rite_payload_kind::session_input_delivery,
            session_input_delivery_size as u32,
        ),
        gate_phase::first_console_write
        | gate_phase::second_console_write
        | gate_phase::third_console_write
        | gate_phase::failure_console_write
            | gate_phase::application_write
            | gate_phase::peer_console_write(_)
        | gate_phase::processor_yield
        // A patch is acknowledged with a bare header: the kernel has nothing
        // to say back about pixels it accepted.
        | gate_phase::display_fill
        | gate_phase::task_exit => (rite_payload_kind::none, 0),
        gate_phase::idle => return Err("ny_vessel_idle_reply"),
    };
    if !reply.has_supported_header()
        || reply.header_size as usize != reply_size
        || reply.status != phase.expected_status(&mode)
        || reply.payload_kind != expected_kind
        || reply.payload_size != expected_payload_size
        || reply.reserved != 0
        || reply.reserved_2 != 0
        || reply.sequence != mode.sequence_at(index)?
        || reply.trace_id != id_128::from_bytes(expected)
    {
        return Err("ny_vessel_reply_invalid");
    }
    Ok(())
}

/// Whether `needle` appears in `haystack`. `core` has no slice search, and
/// what is wanted here is weaker than equality on purpose: the runtime's
/// failure message must name its cause without this fixture owning its words.
fn contains_subsequence(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn maskable_interrupts_are_disabled() -> bool {
    let flags: u64;
    // SAFETY: Reading RFLAGS is non-mutating and this proof runs at CPL0.
    unsafe {
        asm!(
            "pushfq",
            "pop {}",
            out(reg) flags,
            options(preserves_flags)
        );
    }
    flags & (1 << 9) == 0
}

fn range_is_zero(range: physical_range, expected_length: u64) -> bool {
    let Some(end) = range.end() else {
        return false;
    };
    if range.length != expected_length
        || range.base & (page_size - 1) != 0
        || end > memory::address_limit
    {
        return false;
    }
    let Ok(base) = usize::try_from(range.base) else {
        return false;
    };
    for offset in 0..expected_length as usize {
        // SAFETY: The allocator extent is identity mapped and remains
        // exclusively borrowed throughout this validation.
        if unsafe { ptr::read_volatile((base as *const u8).add(offset)) } != 0 {
            return false;
        }
    }
    true
}

fn fail(reason: &'static str) -> ! {
    let mut serial = serial_port::com1();
    serial.initialize();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.ny_vessel.failed","level":"fatal","reason":"{reason}"}}"#
    );
    super::qemu_exit_failure();
    super::halt_forever()
}
