//! Controlled CPL3 proof of a disjoint private RW/NX replacement beside retained RX.
//! This separate image never alters or redirects the Linux interpreter/libc.
use super::application_cpu::{self, x86_64_application_enter, x86_64_application_resume_kernel};
use super::controlled_source_plan::{caller_code, caller_stack_end};
use super::linux_loader_reply::{frame_words, returned_frame};
use super::linux_loader_source::source_controller;
use super::owned_execution::loader_mapping_lifetime::{
    execute_context, lifetime_context, loader_execute_observation, loader_write_observation,
};
use super::owned_execution::{owned_execution_group, tls_bases_are_zero, user_stack_top};
use super::owned_source_plan::owned_source_image;
use super::scheduler_test::scheduler_frame;
use super::{descriptors, exceptions, interrupts, linux_syscall, paging, task_tls};
use crate::circle::circle_table;
use crate::console::serial_port;
use crate::identity::task_identity;
use crate::memory::{
    self,
    physical::{frame_accounting, frame_allocator},
};
use crate::scheduler::{
    scheduler_call_authorization, scheduler_context, scheduler_table,
    scheduler_veil_wait_authorization,
};
use crate::task::{task_state, task_table};
use crate::time::monotonic_instant;
use anomalous_veil_protocol::native_status;
use anomalous_veil_protocol::source_mapping::source_mapping_request;
use anomalous_veil_protocol::source_mapping_execute::{
    execute_words, source_mapping_execute_call, source_mapping_execute_request,
    source_mapping_retained_context,
};
use anomalous_veil_protocol::source_mapping_lifetime::{
    source_mapping_control_request, source_mapping_handle,
};
use anomalous_veil_protocol::source_mapping_write::{
    source_mapping_write_call, source_mapping_write_request, write_words,
};
use anomalous_veil_protocol::source_read::source_binding;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering};
use core::{arch::asm, cell::UnsafeCell, fmt::Write, ptr};

#[cfg(feature = "source_mapping_zero_test")]
#[path = "source_mapping_write_runtime/zero.rs"]
mod zero;

#[cfg(not(feature = "source_mapping_zero_test"))]
const source_name: &[u8] = b"opt/anomalous/source-mapping-write";
#[cfg(feature = "source_mapping_zero_test")]
const source_name: &[u8] = b"opt/anomalous/source-mapping-zero";
const source_grant: u64 = anomalous_veil_protocol::source_read::source_grant;
const mapping_base: u64 = 0x1_0000_0000;
const rx_base: u64 = mapping_base + 4096;
const rw_base: u64 = mapping_base + 8192;
const rw_length: u64 = 8192;
const zero_proof: bool = cfg!(feature = "source_mapping_zero_test");
const source_length: u64 = if zero_proof { 6 * 4096 } else { 5 * 4096 };
const mapping_length: u64 = if zero_proof { 0x10d90 } else { source_length };
const reply_count: usize = if zero_proof { 4 } else { 3 };
const nonce_base: u64 = 0x7265_785f_6e6f_6e63;
const post_return_mask: u64 = 0x55aa_55aa_55aa_55aa;
const completion_status: u64 = 0x4558;
const facts_length: usize = if zero_proof { 152 } else { 144 };

fn reply_address(sequence: u64) -> Option<u64> {
    match sequence {
        1 => Some(mapping_base),
        2 => Some(rx_base),
        3 => Some(rw_base),
        #[cfg(feature = "source_mapping_zero_test")]
        4 => Some(zero::base),
        _ => None,
    }
}

static next_incarnation: AtomicU64 = AtomicU64::new(1);
static active: AtomicPtr<runtime> = AtomicPtr::new(ptr::null_mut());
static dispatch_active: AtomicBool = AtomicBool::new(false);
static storage_busy: AtomicBool = AtomicBool::new(false);
struct retained<T>(UnsafeCell<core::mem::MaybeUninit<T>>);
// SAFETY: Sole BSP, IF/NMI excluded. Every owner stays in this static storage
// until hardware state, dispatch, sources and mappings have been withdrawn.
unsafe impl<T> Sync for retained<T> {}
static storage: retained<runtime> = retained(UnsafeCell::new(core::mem::MaybeUninit::uninit()));

unsafe extern "C" {
    fn x86_64_native_application_gate_entry();
    static x86_64_source_mapping_write_facts_start: u8;
    static x86_64_source_mapping_write_facts_end: u8;
    static x86_64_source_mapping_write_payload_start: u8;
    static x86_64_source_mapping_write_payload_end: u8;
    static x86_64_source_mapping_write_data_start: u8;
    static x86_64_source_mapping_write_data_end: u8;
    static kernel_rodata_start: u8;
    static kernel_rodata_end: u8;
}
macro_rules! address {
    ($symbol:ident) => {{
        let result: u64;
        // SAFETY: Linker address materialization performs no memory access.
        unsafe { asm!("lea {out}, [rip + {symbol}]", out = out(reg) result,
            symbol = sym $symbol, options(nomem, nostack, preserves_flags)); }
        result
    }};
}
macro_rules! lifetime {
    ($state:ident) => {
        lifetime_context {
            tasks: &$state.tasks,
            scheduler: &$state.scheduler,
            authorization: $state.pending.as_ref().unwrap(),
            binding: $state.binding,
            sequence: $state.sequence,
            incarnation: $state.incarnation,
        }
    };
}
macro_rules! execute {
    ($state:ident) => {
        execute_context {
            tasks: &$state.tasks,
            scheduler: &$state.scheduler,
            authorization: $state.pending.as_ref().unwrap(),
            binding: $state.binding,
            sequence: $state.sequence,
            incarnation: $state.incarnation,
        }
    };
}

struct runtime {
    circles: circle_table,
    tasks: task_table,
    scheduler: scheduler_table,
    identities: [task_identity; 3],
    execution: owned_execution_group<3>,
    cpu: application_cpu::cpu_session_group<3>,
    tls: task_tls::session_group<3>,
    source: Option<source_controller>,
    binding: source_binding,
    creation: Option<source_mapping_request>,
    ready_observation: Option<loader_execute_observation>,
    observation: Option<loader_write_observation>,
    write_ready: Option<loader_write_observation>,
    write_request: Option<source_mapping_write_request>,
    #[cfg(feature = "source_mapping_zero_test")]
    zero_ready: Option<zero::observation>,
    #[cfg(feature = "source_mapping_zero_test")]
    zero_copy_verified: bool,
    pending: Option<scheduler_call_authorization>,
    waiting: Option<scheduler_veil_wait_authorization>,
    request: [u8; 80],
    execute_bytes: [u8; 96],
    scratch: [u8; 4096],
    readback: [u8; 4096],
    reply_frames: [[[u64; 22]; 2]; reply_count],
    correlations: [[u64; 4]; reply_count],
    gate_frames: [[u64; 22]; 2],
    fault_frame: [u64; 22],
    gate_offsets: [u64; 4],
    fault_offsets: [u64; 4],
    syscall_offsets: [u64; reply_count],
    timer_offsets: [u64; 3],
    timer_frames: [[u64; 22]; 2],
    write_timer_returns: u64,
    timer_queries: u64,
    scenario: u64,
    incarnation: u64,
    sequence: u64,
    calls: u64,
    caller_returns: u64,
    gate_returns: u64,
    write_rejections: u64,
    copy_rejections: u64,
    boundary_bytes: [u64; 2],
    entries: u64,
    last_tick: u64,
    selected: usize,
    started: [bool; 3],
    terminal: [bool; 3],
    retained: bool,
    published: bool,
    inspected: bool,
    executed: bool,
    fault_verified: bool,
    fault_cr2: u64,
    caller_root: u64,
    kernel_cr3: u64,
    bootstrap_stack: u64,
    kernel_stack: u64,
    original_ts: u64,
    initial_free: usize,
    final_free: usize,
}

fn controls_clear() -> bool {
    let cr4: u64;
    // SAFETY: Read-only privileged control inspection at CPL0.
    unsafe {
        asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags));
    }
    // Legacy CPU ownership only: no LA57/FSGSBASE/PCID/XSAVE/CET or keys.
    cr4 & ((1 << 12) | (1 << 16) | (1 << 17) | (1 << 18) | (1 << 22) | (1 << 23) | (1 << 24)) == 0
}

fn linked_span(start: u64, end: u64, limit: u64) -> &'static [u8] {
    if start < address!(kernel_rodata_start)
        || end <= start
        || end > address!(kernel_rodata_end)
        || end - start > limit
    {
        fail("write_linked_extent");
    }
    // SAFETY: Complete immutable linked rodata extent checked above.
    unsafe { core::slice::from_raw_parts(start as *const u8, (end - start) as usize) }
}

impl runtime {
    fn frame_owned(&self, frame: *const scheduler_frame) -> bool {
        self.selected < 3
            && self.execution.frame_owned(self.selected, frame)
            && self.execution.root(self.selected).ok() == Some(paging::read_cr3())
            && self.execution.transition_stack_top(self.selected).ok()
                == Some(unsafe { descriptors::selected_privilege_stack_top() })
            && self.cpu.controls_are_active()
            && controls_clear()
            && self
                .scheduler
                .snapshot(&self.tasks)
                .is_ok_and(|s| s.current() == Some(self.identities[self.selected]))
            && self
                .tasks
                .snapshot(self.identities[self.selected])
                .is_ok_and(|s| s.state() == task_state::running && s.context_attached())
    }

    fn frame_valid(&self, frame: *const scheduler_frame) -> bool {
        if !self.frame_owned(frame) {
            return false;
        }
        // SAFETY: Exact complete retained supervisor frame authenticated above.
        let value = unsafe { ptr::read(frame) };
        self.execution.validate_return_frame(self.selected, value)
            && value.flags & !0x25_0fd7 == 0
            && (!self.started[self.selected] || value.flags & 0x202 == 0x202)
    }

    fn select(&mut self, index: usize) -> *mut scheduler_frame {
        // SAFETY: Prior CPU state saved; exact owners/root/stack remain retained.
        unsafe { self.execution.select(index) }.unwrap_or_else(|e| fail(e));
        let stack = self
            .execution
            .transition_stack_top(index)
            .unwrap_or_else(|e| fail(e));
        if !unsafe { self.cpu.select_linux_entry(stack, index == 0) }
            || !self.cpu.linux_entry_matches(stack, index == 0)
        {
            fail("write_select_entry");
        }
        self.selected = index;
        let frame = self.execution.frame(index).unwrap_or_else(|e| fail(e));
        if !self.frame_valid(frame) {
            fail("write_selected_frame");
        }
        frame
    }

    fn capture(&mut self, frame: *const scheduler_frame) {
        if !self.frame_valid(frame) {
            fail("write_capture_frame");
        }
        // SAFETY: Current owned frame/root/TSS authenticated; assembly captured FS.
        unsafe {
            self.tls
                .consume_entry(self.identities[self.selected], frame)
        }
        .unwrap_or_else(|e| fail(e.reason()));
        if !self.tls.kernel_is_clean() || !unsafe { self.cpu.save_current(self.selected) } {
            fail("write_capture_cpu");
        }
        self.entries += 1;
        if self.entries >= 10000 {
            fail("write_entry_budget");
        }
    }

    fn stage(&mut self, frame: *const scheduler_frame) {
        if !self.frame_valid(frame) {
            fail("write_return_frame");
        }
        // SAFETY: Exact retained destination and committed instruction admission.
        unsafe { self.tls.stage_return(self.identities[self.selected], frame) }
            .unwrap_or_else(|e| fail(e.reason()));
        if !unsafe { self.cpu.restore_task(self.selected) } {
            fail("write_restore_cpu");
        }
    }

    fn authenticated(&mut self) -> bool {
        self.selected == 2
            && self.sequence != 0
            && self.pending.as_ref().is_some_and(|authority| {
                authority.caller() == self.identities[0]
                    && authority.veil() == self.identities[2]
                    && self
                        .execution
                        .validate_suspended_caller(
                            &self.tasks,
                            &self.circles,
                            &self.scheduler,
                            authority,
                        )
                        .is_ok()
            })
    }

    fn retire_tls(&mut self, index: usize) {
        self.tls
            .retire(self.identities[index])
            .unwrap_or_else(|e| fail(e.reason()));
        self.terminal[index] = true;
    }

    fn mapping_call(&mut self, value: scheduler_frame) -> Result<(u64, u64), native_status> {
        if !self.authenticated()
            || self.waiting.is_some()
            || self.scratch.iter().chain(&self.readback).any(|b| *b != 0)
        {
            return Err(native_status::denied);
        }
        let caller = self.execution.frame(0).map_err(|_| native_status::denied)?;
        // SAFETY: Sealed suspended-caller validation authenticated the full frame.
        let before = frame_words(unsafe { ptr::read(caller) });
        if before != self.reply_frames[(self.sequence - 1) as usize][0] {
            fail("write_mapping_frame");
        }
        let correlation = self.pending.as_ref().unwrap().correlation_words();
        let arguments = [
            value.destination_index,
            value.source_index,
            value.data,
            value.register_10,
            value.register_8,
            value.register_9,
        ];
        let result = (|| {
            if value.accumulator == 26 {
                if self.sequence != 1 || self.retained {
                    return Err(native_status::invalid);
                }
                let request =
                    source_mapping_request::decode(self.sequence, self.binding, arguments)?;
                if request.base() != mapping_base || request.byte_length() != mapping_length {
                    return Err(native_status::invalid);
                }
                let context = lifetime!(self);
                memory::with_frame_allocator(|allocator| {
                    // SAFETY: Real source and exact inactive caller are retained;
                    // no dispatch or alias/source borrow escapes this transaction.
                    unsafe {
                        self.execution.retain_loader_mapping(
                            allocator,
                            context,
                            &mut self.circles,
                            request,
                            &mut self.source,
                            (&mut self.scratch, &mut self.readback),
                        )
                    }
                })
                .unwrap_or_else(|e| fail(e.reason()))?;
                self.creation = Some(request);
                self.retained = true;
                return Ok((1, self.incarnation));
            }
            if value.accumulator == 30 {
                if self.sequence != 2
                    || !self.inspected
                    || self.executed
                    || self.execute_bytes != [0; 96]
                {
                    return Err(native_status::invalid);
                }
                let transport = source_mapping_execute_call::decode(self.sequence, arguments)?;
                let copied = self
                    .execution
                    .copy_from_user(
                        &self.tasks,
                        &self.circles,
                        &self.scheduler,
                        self.identities[2],
                        transport.address(),
                        &mut self.execute_bytes,
                    )
                    .map_err(|_| native_status::bad_copy);
                let words = execute_words(self.execute_bytes);
                self.execute_bytes.fill(0);
                copied?;
                let retained_context = source_mapping_retained_context::new(
                    self.creation.unwrap(),
                    self.binding,
                    source_mapping_handle::new(1, self.incarnation)?,
                )?;
                let request = source_mapping_execute_request::decode(
                    self.sequence,
                    self.binding,
                    retained_context,
                    words,
                )?;
                if request.base() != rx_base
                    || request.byte_length() != 4096
                    || request.source_offset() != 4096
                {
                    return Err(native_status::invalid);
                }
                let context = execute!(self);
                let observation = memory::with_frame_allocator(|allocator| {
                    self.execution.prepare_loader_mapping_execute(
                        allocator,
                        context,
                        &self.circles,
                        request,
                        (&mut self.scratch, &mut self.readback),
                    )
                })
                .unwrap_or_else(|e| fail(e.reason()))?;
                self.ready_observation = Some(observation);
                self.executed = true;
                return Ok((1, 4096));
            }
            if value.accumulator == 32 {
                if self.sequence != 3
                    || !self.executed
                    || self.write_request.is_some()
                    || self.execute_bytes != [0; 96]
                {
                    return Err(native_status::invalid);
                }
                let transport = source_mapping_write_call::decode(self.sequence, arguments)?;
                let copied = self
                    .execution
                    .copy_from_user(
                        &self.tasks,
                        &self.circles,
                        &self.scheduler,
                        self.identities[2],
                        transport.address(),
                        &mut self.execute_bytes,
                    )
                    .map_err(|_| native_status::bad_copy);
                let words = write_words(self.execute_bytes);
                self.execute_bytes.fill(0);
                copied?;
                let retained_context = source_mapping_retained_context::new(
                    self.creation.unwrap(),
                    self.binding,
                    source_mapping_handle::new(1, self.incarnation)?,
                )?;
                let previous = source_mapping_execute_request::decode(
                    2,
                    self.binding,
                    retained_context,
                    [
                        2,
                        1,
                        self.incarnation,
                        source_grant,
                        source_length,
                        self.binding.fnv64(),
                        rx_base,
                        4096,
                        4096,
                        5,
                        0,
                        0,
                    ],
                )?;
                let request = source_mapping_write_request::decode(
                    self.sequence,
                    self.binding,
                    retained_context,
                    previous,
                    words,
                )?;
                if request.base() != rw_base
                    || request.byte_length() != rw_length
                    || request.source_offset() != 8192
                {
                    return Err(native_status::invalid);
                }
                // Stage inert metadata only. Actual mutation and completion hold
                // the prepared scheduler capability within the retained owner.
                self.write_request = Some(request);
                return Ok((1, rw_length));
            }
            let handle = source_mapping_handle::new(1, self.incarnation)?;
            source_mapping_control_request::decode(self.sequence, handle, arguments)?;
            if self.sequence != 1 || !self.retained {
                return Err(native_status::invalid);
            }
            match value.accumulator {
                27 if !self.published => {
                    let context = lifetime!(self);
                    memory::with_frame_allocator(|allocator| {
                        // SAFETY: Sealed caller stays blocked throughout publication.
                        unsafe {
                            self.execution.publish_loader_mapping(
                                allocator,
                                context,
                                &mut self.circles,
                            )
                        }
                    })
                    .unwrap_or_else(|e| fail(e.reason()))?;
                    self.published = true;
                    Ok((mapping_length.div_ceil(4096), source_length / 4096))
                }
                28 if self.published && !self.inspected => {
                    let context = lifetime!(self);
                    // SAFETY: Current veil, inactive caller and immutable owner
                    // remain held while disjoint BSS buffers are read and wiped.
                    unsafe {
                        self.execution.inspect_loader_mapping(
                            context,
                            &self.circles,
                            (&mut self.scratch, &mut self.readback),
                        )
                    }?;
                    self.inspected = true;
                    Ok((source_length, self.binding.fnv64()))
                }
                _ => Err(native_status::invalid),
            }
        })();
        if self.pending.as_ref().unwrap().correlation_words() != correlation
            || frame_words(unsafe { ptr::read(caller) }) != before
            || self.execute_bytes != [0; 96]
            || self.scratch.iter().chain(&self.readback).any(|b| *b != 0)
        {
            fail("write_mapping_effect");
        }
        if self.sequence == 3 && result.is_err() {
            self.write_rejections += 1;
        }
        result
    }

    fn complete(
        &mut self,
        frame: *mut scheduler_frame,
        value: scheduler_frame,
    ) -> *mut scheduler_frame {
        if !self.authenticated()
            || value.destination_index != self.sequence
            || [
                value.data,
                value.register_10,
                value.register_8,
                value.register_9,
            ] != [0; 4]
            || reply_address(self.sequence) != Some(value.source_index)
            || (self.sequence == 3 && self.write_request.is_none())
            || (self.sequence == 1 && !self.inspected)
            || (self.sequence == 2 && !self.executed)
        {
            fail("write_completion_request");
        }
        let caller = self.execution.frame(0).unwrap_or_else(|e| fail(e));
        // SAFETY: Complete retained saved caller frame authenticated above.
        let before = unsafe { ptr::read(caller) };
        let index = (self.sequence - 1) as usize;
        if frame_words(before) != self.reply_frames[index][0] {
            fail("write_completion_frame");
        }
        let creation_ticket = if self.sequence == 1 {
            let context = lifetime!(self);
            Some(
                memory::with_frame_allocator(|allocator| {
                    // SAFETY: Exact creation-bound sealed invocation and saved frame.
                    unsafe {
                        self.execution.prepare_loader_mapping_resume(
                            allocator,
                            context,
                            &self.circles,
                            value.source_index,
                        )
                    }
                })
                .unwrap_or_else(|e| fail(e.reason()))
                .unwrap_or_else(|_| fail("write_create_ticket")),
            )
        } else {
            None
        };
        let execute_ticket = if self.sequence == 2 {
            let context = execute!(self);
            Some(
                memory::with_frame_allocator(|allocator| {
                    self.execution.prepare_loader_execute_resume(
                        allocator,
                        context,
                        &self.circles,
                        value.source_index,
                    )
                })
                .unwrap_or_else(|e| fail(e.reason()))
                .unwrap_or_else(|_| fail("write_resume_ticket")),
            )
        } else {
            None
        };
        let sequence = self.sequence;
        #[cfg(feature = "source_mapping_zero_test")]
        let zero_request = (sequence == 4).then(|| self.zero_request());
        let prepared = self
            .scheduler
            .prepare_call_reply(&mut self.tasks, &mut self.pending, &mut self.waiting)
            .unwrap_or_else(|_| fail("write_reply_prepare"));
        if prepared.transition().task() != self.identities[0]
            || prepared.transition().context() != scheduler_context::saved
        {
            fail("write_reply_task");
        }
        match sequence {
            3 => {
                let request = self.write_request.unwrap();
                let mut observation = loader_write_observation::default();
                memory::with_frame_allocator(|allocator| {
                    self.execution.complete_loader_mapping_write(
                        allocator,
                        prepared,
                        &self.circles,
                        self.binding,
                        sequence,
                        self.incarnation,
                        request,
                        (&mut self.scratch, &mut self.readback),
                        &mut observation,
                    )
                })
                .unwrap_or_else(|e| fail(e.reason()))
                .unwrap_or_else(|_| fail("write_resume_commit"));
                self.write_ready = Some(observation);
            }
            #[cfg(feature = "source_mapping_zero_test")]
            4 => {
                let mut observation = zero::observation::default();
                memory::with_frame_allocator(|allocator| {
                    self.execution.complete_loader_mapping_zero(
                        allocator,
                        prepared,
                        &self.circles,
                        self.binding,
                        sequence,
                        self.incarnation,
                        zero_request.unwrap(),
                        (&mut self.scratch, &mut self.readback),
                        &mut observation,
                    )
                })
                .unwrap_or_else(|e| fail(e.reason()))
                .unwrap_or_else(|_| fail("zero_resume_commit"));
                self.zero_ready = Some(observation);
            }
            2 => {
                // The owner consumes the prepared scheduler capability and
                // verifies the RAX-only frame effect before admitting use.
                self.execution
                    .commit_loader_execute_resume(execute_ticket.unwrap(), prepared, &self.circles)
                    .unwrap_or_else(|_| fail("write_resume_commit"));
            }
            _ => {
                prepared.commit();
                // SAFETY: Creation ticket authenticates this exact retained frame.
                unsafe {
                    (*caller).accumulator = value.source_index;
                }
            }
        }
        // SAFETY: Both frames are exact retained private supervisor frames. The
        // caller's only permitted effect is RAX; the veil receives a delayed ack.
        unsafe {
            (*frame).accumulator = 0;
            (*frame).data = sequence;
            (*frame).counter = 0;
            self.reply_frames[index][1] = frame_words(ptr::read(caller));
        }
        if self.reply_frames[index][1] != frame_words(returned_frame(before, value.source_index)) {
            fail("write_reply_frame_effect");
        }
        if let Some(ticket) = creation_ticket {
            self.execution
                .commit_loader_mapping_resume(ticket)
                .unwrap_or_else(|_| fail("write_creation_commit"));
        }
        self.sequence = 0;
        self.request.fill(0);
        self.caller_returns += 1;
        self.select(0)
    }

    fn finish(&mut self) -> u64 {
        self.scheduler
            .complete_current(&mut self.tasks, self.identities[1])
            .unwrap_or_else(|_| fail("write_finish_peer"));
        self.retire_tls(1);
        // SAFETY: All tasks terminal, mappings retained; no user CPU state live.
        unsafe { self.execution.restore_bootstrap() }.unwrap_or_else(|e| fail(e));
        if paging::read_cr3() != self.kernel_cr3
            || unsafe { descriptors::selected_privilege_stack_top() } != self.bootstrap_stack
            || self.kernel_stack == 0
            || !unsafe { self.cpu.finish() }
        {
            fail("write_bootstrap_restore");
        }
        active.store(ptr::null_mut(), Ordering::Release);
        dispatch_active.store(false, Ordering::Release);
        self.kernel_stack
    }
}

#[inline(never)]
fn initialize(allocator: &mut frame_allocator<'_>, scenario: u64) {
    if storage_busy.swap(true, Ordering::AcqRel) {
        fail("write_storage_busy");
    }
    let facts = linked_span(
        address!(x86_64_source_mapping_write_facts_start),
        address!(x86_64_source_mapping_write_facts_end),
        facts_length as u64,
    );
    if facts.len() != facts_length {
        fail("write_facts_length");
    }
    let binding = source_binding::decode(&facts[..32]).unwrap_or_else(|_| fail("write_binding"));
    if binding.grant() != source_grant || binding.length() != source_length {
        fail("write_binding_extent");
    }
    let payload = linked_span(
        address!(x86_64_source_mapping_write_payload_start),
        address!(x86_64_source_mapping_write_payload_end),
        32768,
    );
    let data = linked_span(
        address!(x86_64_source_mapping_write_data_start),
        address!(x86_64_source_mapping_write_data_end),
        8192,
    );
    let pointer = storage.0.get().cast::<runtime>();
    // SAFETY: Exclusive uninitialized BSS. Each nontrivial field is written
    // before a runtime reference exists; arrays/scalars are zero-initialized
    // individually to avoid constructing the whole runtime on the stack.
    unsafe {
        ptr::addr_of_mut!((*pointer).circles).write(circle_table::new_loader_runtime());
        ptr::addr_of_mut!((*pointer).tasks).write(task_table::new());
        ptr::addr_of_mut!((*pointer).scheduler).write(scheduler_table::new(3).unwrap());
        ptr::addr_of_mut!((*pointer).execution).write(owned_execution_group::new());
        ptr::addr_of_mut!((*pointer).cpu).write(application_cpu::cpu_session_group::new());
        ptr::addr_of_mut!((*pointer).tls).write(task_tls::session_group::new());
        ptr::addr_of_mut!((*pointer).source).write(Some(
            source_controller::new_configured(
                binding.grant(),
                binding.length(),
                binding.fnv64(),
                source_name,
                source_length,
            )
            .unwrap_or_else(|e| fail(e.as_str())),
        ));
        ptr::addr_of_mut!((*pointer).binding).write(binding);
        ptr::addr_of_mut!((*pointer).creation).write(None);
        ptr::addr_of_mut!((*pointer).ready_observation).write(None);
        ptr::addr_of_mut!((*pointer).observation).write(None);
        ptr::addr_of_mut!((*pointer).write_ready).write(None);
        ptr::addr_of_mut!((*pointer).write_request).write(None);
        #[cfg(feature = "source_mapping_zero_test")]
        {
            ptr::addr_of_mut!((*pointer).zero_ready).write(None);
            ptr::addr_of_mut!((*pointer).zero_copy_verified).write(false);
        }
        ptr::addr_of_mut!((*pointer).pending).write(None);
        ptr::addr_of_mut!((*pointer).waiting).write(None);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).request), 0, 1);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).execute_bytes), 0, 1);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).scratch), 0, 1);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).readback), 0, 1);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).reply_frames), 0, 1);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).correlations), 0, 1);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).gate_frames), 0, 1);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).fault_frame), 0, 1);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).timer_frames), 0, 1);
        ptr::addr_of_mut!((*pointer).write_timer_returns).write(0);
        ptr::addr_of_mut!((*pointer).timer_queries).write(0);
        let word = |i: usize| u64::from_le_bytes(facts[i * 8..i * 8 + 8].try_into().unwrap());
        let gates = core::array::from_fn(|i| word(4 + i));
        let faults = core::array::from_fn(|i| word(8 + i));
        let syscalls: [u64; reply_count] =
            core::array::from_fn(|index| word(if index < 3 { 12 + index } else { 18 }));
        let timers = [word(15), word(16), word(17)];
        if timers[0] < syscalls[2]
            || timers[1].checked_sub(timers[0]) != Some(64)
            || timers[1] >= 0x1500
            || timers[2] >= timers[0]
            || timers[2] < syscalls[2]
        {
            fail("write_timer_sites");
        }
        ptr::addr_of_mut!((*pointer).timer_offsets).write(timers);
        #[cfg(feature = "source_mapping_zero_test")]
        if syscalls[3] < timers[1] || syscalls[3] >= 0x1500 {
            fail("zero_syscall_site");
        }
        for (i, gate) in gates.iter().enumerate() {
            if *gate < 0x1500 + i as u64 * 0x180
                || *gate >= 0x1680 + i as u64 * 0x180
                || faults[i] >= source_length
                || syscalls[..2].iter().any(|v| *v < 2 || *v >= 4096)
                || syscalls[2] < 0x1102
                || syscalls[2] >= 0x1400
            {
                fail("write_fixture_sites");
            }
        }
        ptr::addr_of_mut!((*pointer).gate_offsets).write(gates);
        ptr::addr_of_mut!((*pointer).fault_offsets).write(faults);
        ptr::addr_of_mut!((*pointer).syscall_offsets).write(syscalls);
        ptr::addr_of_mut!((*pointer).scenario).write(scenario);
        ptr::addr_of_mut!((*pointer).incarnation).write(
            next_incarnation
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                    v.checked_add(1).filter(|_| v != 0)
                })
                .unwrap_or_else(|_| fail("write_incarnation_exhausted")),
        );
        ptr::addr_of_mut!((*pointer).sequence).write(0);
        ptr::addr_of_mut!((*pointer).calls).write(0);
        ptr::addr_of_mut!((*pointer).caller_returns).write(0);
        ptr::addr_of_mut!((*pointer).gate_returns).write(0);
        ptr::addr_of_mut!((*pointer).write_rejections).write(0);
        ptr::addr_of_mut!((*pointer).copy_rejections).write(0);
        ptr::addr_of_mut!((*pointer).boundary_bytes).write([0; 2]);
        ptr::addr_of_mut!((*pointer).entries).write(0);
        ptr::addr_of_mut!((*pointer).last_tick).write(0);
        ptr::addr_of_mut!((*pointer).selected).write(0);
        ptr::addr_of_mut!((*pointer).started).write([true, false, false]);
        ptr::addr_of_mut!((*pointer).terminal).write([false; 3]);
        ptr::addr_of_mut!((*pointer).retained).write(false);
        ptr::addr_of_mut!((*pointer).published).write(false);
        ptr::addr_of_mut!((*pointer).inspected).write(false);
        ptr::addr_of_mut!((*pointer).executed).write(false);
        ptr::addr_of_mut!((*pointer).fault_verified).write(false);
        ptr::addr_of_mut!((*pointer).fault_cr2).write(0);
        ptr::addr_of_mut!((*pointer).kernel_cr3).write(paging::read_cr3());
        ptr::addr_of_mut!((*pointer).bootstrap_stack)
            .write(descriptors::selected_privilege_stack_top());
        ptr::addr_of_mut!((*pointer).kernel_stack).write(0);
        ptr::addr_of_mut!((*pointer).original_ts).write(paging::read_cr0() & 8);
        ptr::addr_of_mut!((*pointer).initial_free).write(allocator.accounting().free);
        ptr::addr_of_mut!((*pointer).final_free).write(0);
        let cpu = &mut *ptr::addr_of_mut!((*pointer).cpu);
        cpu.prepare_linux().unwrap_or_else(|e| fail(e));
        let source = (&mut *ptr::addr_of_mut!((*pointer).source))
            .as_mut()
            .unwrap();
        source
            .import(allocator)
            .unwrap_or_else(|e| fail(e.as_str()));
        if !source.is_ready()
            || source.length() != source_length
            || source.observed_fnv64() != binding.fnv64()
            || source.chunks() != source_length / 4096
        {
            fail("write_source_import");
        }
        let image = owned_source_image::new(
            super::controlled_source_plan::input(),
            source.reader().unwrap_or_else(|e| fail(e.as_str())),
        )
        .unwrap_or_else(|_| fail("write_initial_image"));
        let execution = &mut *ptr::addr_of_mut!((*pointer).execution);
        let circles = &mut *ptr::addr_of_mut!((*pointer).circles);
        let tasks = &mut *ptr::addr_of_mut!((*pointer).tasks);
        let native = (
            (payload.as_ptr() as u64, payload.len() as u64),
            (data.as_ptr() as u64, data.len() as u64),
        );
        execution
            .prepare_loader_entry(
                allocator,
                circles,
                super::prepared_launch::source_launch_profile::controlled_execute,
                image,
                [native; 2],
            )
            .unwrap_or_else(|e| fail(e));
        for index in 1..3 {
            execution
                .write_data(index, 0, index as u64)
                .unwrap_or_else(|e| fail(e));
        }
        let identities = core::array::from_fn(|index| {
            execution
                .commit(index, tasks, circles, 801 + index as u64)
                .unwrap_or_else(|e| fail(e))
        });
        ptr::addr_of_mut!((*pointer).identities).write(identities);
        ptr::addr_of_mut!((*pointer).caller_root)
            .write(execution.root(0).unwrap_or_else(|e| fail(e)));
        let frame = execution.frame(0).unwrap_or_else(|e| fail(e));
        (*frame).flags = 0x202;
        (*frame).register_15 = scenario;
        (*frame).data = 0;
        (*frame).frame_pointer = 0;
        let scheduler = &mut *ptr::addr_of_mut!((*pointer).scheduler);
        for id in identities {
            scheduler
                .admit(circles, tasks, id)
                .unwrap_or_else(|_| fail("write_admit"));
        }
        execution.activate(allocator).unwrap_or_else(|e| fail(e));
        (&mut *ptr::addr_of_mut!((*pointer).tls))
            .prepare(identities)
            .unwrap_or_else(|e| fail(e.reason()));
    }
}

fn enter_dispatch() -> &'static mut runtime {
    if dispatch_active.swap(true, Ordering::AcqRel) || interrupts::interrupts_enabled() {
        fail("write_reentry");
    }
    let pointer = active.load(Ordering::Acquire);
    if pointer.is_null() {
        fail("write_inactive");
    }
    // SAFETY: Serialized IF-clear handler uniquely borrows stable retained BSS.
    unsafe { &mut *pointer }
}
fn leave_dispatch(state: &mut runtime, frame: *mut scheduler_frame) -> *mut scheduler_frame {
    state.stage(frame);
    dispatch_active.store(false, Ordering::Release);
    frame
}
pub(super) fn is_active() -> bool {
    !active.load(Ordering::Acquire).is_null()
}
pub(super) fn user_frame_valid(frame: *const interrupts::interrupt_frame) -> bool {
    let pointer = active.load(Ordering::Acquire);
    // SAFETY: Interrupt entry is serialized before dispatch borrows this owner.
    !pointer.is_null() && unsafe { (&*pointer).frame_valid(frame.cast()) }
}
pub(super) fn install_gate() -> bool {
    // SAFETY: Exclusive exception initialization installs the existing CPL3 gate.
    unsafe {
        super::idt::install_gate(
            0xf4,
            x86_64_native_application_gate_entry as *const () as u64,
            descriptors::kernel_code_selector,
            0,
            super::idt::user_interrupt_gate_attributes,
        )
    }
}
pub(super) fn timer(
    frame: *mut interrupts::interrupt_frame,
    observed: monotonic_instant,
) -> Option<*mut interrupts::interrupt_frame> {
    let state = enter_dispatch();
    state.capture(frame.cast());
    if observed.timebase().slot() != 0
        || observed.timebase().generation() != crate::time::boot_timebase_generation
        || observed.tick() <= state.last_tick
    {
        fail("write_timer");
    }
    state.last_tick = observed.tick();
    // SAFETY: capture authenticated the entire current supervisor frame.
    let value = unsafe { ptr::read(frame.cast::<scheduler_frame>()) };
    let offset = value.instruction_pointer.checked_sub(mapping_base);
    if state.selected == 0
        && state.write_ready.is_some()
        && state.write_timer_returns == 0
        && offset.is_some_and(|v| {
            v >= state.timer_offsets[0]
                && v < state.timer_offsets[1]
                && (v - state.timer_offsets[0]).is_multiple_of(2)
        })
    {
        state.timer_frames[0] = frame_words(value);
        state.stage(frame.cast());
        state.timer_frames[1] = frame_words(unsafe { ptr::read(frame.cast::<scheduler_frame>()) });
        if state.timer_frames[0] != state.timer_frames[1] {
            fail("write_timer_frame_effect");
        }
        state.write_timer_returns = 1;
        dispatch_active.store(false, Ordering::Release);
        Some(frame)
    } else {
        Some(leave_dispatch(state, frame.cast()).cast())
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn x86_64_linux_syscall_dispatch(
    frame: *mut scheduler_frame,
) -> *mut scheduler_frame {
    let state = enter_dispatch();
    state.capture(frame);
    if state.selected != 0
        || state.sequence != 0
        || state.pending.is_some()
        || state.caller_returns >= reply_count as u64
        || state.calls != state.caller_returns
    {
        fail("write_raw_state");
    }
    // SAFETY: capture authenticated the complete hardware frame and saved CPU.
    let value = unsafe { ptr::read(frame) };
    let index = state.calls as usize;
    if !linux_syscall::entry_frame_matches_hardware(value)
        || value.instruction_pointer
            != (if index >= 2 {
                mapping_base
            } else {
                caller_code
            }) + state.syscall_offsets[index]
    {
        fail("write_raw_site");
    }
    let mut bytes = [0; 2];
    state
        .execution
        .copy_from_user(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            state.identities[0],
            value.instruction_pointer - 2,
            &mut bytes,
        )
        .unwrap_or_else(|_| fail("write_raw_copy"));
    if bytes != [0x0f, 0x05] {
        fail("write_raw_bytes");
    }
    let sequence = state.calls + 1;
    let request = anomalous_veil_protocol::invocation::new(
        sequence,
        value.accumulator,
        [
            value.destination_index,
            value.source_index,
            value.data,
            value.register_10,
            value.register_8,
            value.register_9,
        ],
    )
    .unwrap_or_else(|_| fail("write_invocation"));
    #[cfg(feature = "source_mapping_zero_test")]
    if sequence == 4 && !zero::invocation_matches(request) {
        fail("zero_raw_shape");
    }
    state.reply_frames[index][0] = frame_words(value);
    let prepared = state
        .scheduler
        .prepare_call_handoff(
            &mut state.tasks,
            state.identities[0],
            state.identities[2],
            &mut state.waiting,
            &mut state.pending,
        )
        .unwrap_or_else(|_| fail("write_handoff"));
    if prepared.transition().task() != state.identities[2]
        || prepared.transition().context()
            != if index == 0 {
                scheduler_context::initial
            } else {
                scheduler_context::saved
            }
    {
        fail("write_handoff_task");
    }
    prepared.commit();
    state.correlations[index] = state.pending.as_ref().unwrap().correlation_words();
    state.sequence = sequence;
    state.request = request.encode();
    state.calls += 1;
    let selected = state.select(2);
    leave_dispatch(state, selected)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn x86_64_native_application_gate_dispatch(
    frame: *mut scheduler_frame,
) -> *mut scheduler_frame {
    let state = enter_dispatch();
    state.capture(frame);
    // SAFETY: Full retained current frame authenticated by capture.
    let value = unsafe { ptr::read(frame) };
    if value.vector != 0xf4 || value.error_code != 0 {
        fail("write_gate_vector");
    }
    if state.selected == 0 && value.accumulator == 33 {
        if state.caller_returns != 3
            || state.write_ready.is_none()
            || state.pending.is_some()
            || state.waiting.is_none()
            || state.gate_returns != 0
            || state.timer_queries >= 4096
            || value.instruction_pointer != mapping_base + state.timer_offsets[2]
            || [
                value.destination_index,
                value.source_index,
                value.data,
                value.register_10,
                value.register_8,
                value.register_9,
            ] != [0; 6]
        {
            fail("write_timer_query");
        }
        state.timer_queries += 1;
        // SAFETY: Exact current frame; controlled telemetry changes only RAX.
        unsafe {
            (*frame).accumulator = state.write_timer_returns;
        }
        return leave_dispatch(state, frame);
    }
    if state.selected == 0 {
        let nonce = nonce_base ^ state.scenario;
        if value.accumulator != 31
            || state.gate_returns != 0
            || state.write_timer_returns != 1
            || state.caller_returns != reply_count as u64
            || !state.executed
            || state.pending.is_some()
            || state.waiting.is_none()
            || value.instruction_pointer
                != mapping_base + state.gate_offsets[state.scenario as usize]
            || value.destination_index != nonce
            || value.register_15 != state.scenario
            || [
                value.source_index,
                value.data,
                value.register_10,
                value.register_8,
                value.register_9,
            ] != [0; 5]
        {
            fail("write_rx_gate");
        }
        let mut bytes = [0; 2];
        state
            .execution
            .copy_from_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                state.identities[0],
                value.instruction_pointer - 2,
                &mut bytes,
            )
            .unwrap_or_else(|_| fail("write_rx_gate_copy"));
        if bytes != [0xcd, 0xf4] {
            fail("write_rx_gate_bytes");
        }
        #[cfg(feature = "source_mapping_zero_test")]
        state.verify_zero_copies();
        let last_address = if zero_proof {
            mapping_base + mapping_length.div_ceil(4096) * 4096 - 1
        } else {
            rw_base + rw_length - 1
        };
        for address in [rw_base - 1, last_address] {
            let mut before = [0; 2];
            let count = if zero_proof && address == last_address {
                1
            } else {
                2
            };
            state
                .execution
                .copy_from_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    state.identities[0],
                    address,
                    &mut before[..count],
                )
                .unwrap_or_else(|_| fail("write_cross_before"));
            let result = state.execution.copy_to_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                state.identities[0],
                address,
                &[0xc3, 0xc3],
            );
            if (count == 2 && result != Err(super::user_copy::user_copy_error::permission_denied))
                || (count == 1 && result.is_ok())
            {
                fail("write_cross_permission");
            }
            let mut after = [0; 2];
            state
                .execution
                .copy_from_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    state.identities[0],
                    address,
                    &mut after[..count],
                )
                .unwrap_or_else(|_| fail("write_cross_after"));
            if before != after {
                fail("write_cross_effect");
            }
            state.copy_rejections += 1;
        }
        for (index, address) in [rw_base, rw_base + rw_length - 1].into_iter().enumerate() {
            let mut byte = [0];
            state
                .execution
                .copy_from_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    state.identities[0],
                    address,
                    &mut byte,
                )
                .unwrap_or_else(|_| fail("write_boundary_readback"));
            state.boundary_bytes[index] = u64::from(byte[0]);
        }
        if state.boundary_bytes != [0xa5, 0x5a] {
            fail("write_boundary_value");
        }
        state.gate_frames[0] = frame_words(value);
        // SAFETY: Only RAX is the declared witness result. In particular RIP,
        // RSP, flags and every other saved register retain hardware values.
        unsafe {
            (*frame).accumulator = nonce;
        }
        state.gate_frames[1] = frame_words(unsafe { ptr::read(frame) });
        if state.gate_frames[1] != frame_words(returned_frame(value, nonce)) {
            fail("write_rx_gate_frame");
        }
        state.gate_returns = 1;
        return leave_dispatch(state, frame);
    }
    let arguments = [
        value.destination_index,
        value.source_index,
        value.data,
        value.register_10,
        value.register_8,
        value.register_9,
    ];
    let reply = match value.accumulator {
        0 => {
            if state.started[state.selected]
                || value.flags != 2
                || value.stack_pointer != user_stack_top
                || arguments != [0; 6]
            {
                fail("write_native_startup");
            }
            state.started[state.selected] = true;
            // SAFETY: Exact initial private frame; enable ordinary timer returns.
            unsafe {
                (*frame).flags = 0x202;
            }
            (0, state.selected as u64, state.scenario)
        }
        24 if state.selected == 2 && state.started[2] => {
            if arguments != [0; 6] || !state.authenticated() {
                fail("write_context");
            }
            (0, state.sequence, state.incarnation)
        }
        26..=28 | 30 | 32 if state.selected == 2 && state.started[2] => {
            match state.mapping_call(value) {
                Ok((a, b)) => (0, a, b),
                Err(status) => (status as u64, 0, 0),
            }
        }
        20 if state.selected == 2 && state.started[2] => {
            let selected = state.complete(frame, value);
            return leave_dispatch(state, selected);
        }
        5 if state.selected == 1
            && state.started[1]
            && state.terminal[0]
            && state.terminal[2]
            && state.fault_verified =>
        {
            if arguments != [0; 6] {
                fail("write_peer_exit");
            }
            let stack = state.finish();
            // SAFETY: All borrows end before nonlocal return to retained bootstrap.
            unsafe { x86_64_application_resume_kernel(completion_status, stack) }
        }
        _ => fail("write_native_operation"),
    };
    // SAFETY: Standard native reply changes only its three declared result words.
    unsafe {
        (*frame).accumulator = reply.0;
        (*frame).data = reply.1;
        (*frame).counter = reply.2;
    }
    leave_dispatch(state, frame)
}

pub(super) fn fault(
    frame: *mut exceptions::exception_frame,
    snapshot: exceptions::exception_snapshot,
) -> Option<*mut exceptions::exception_frame> {
    let state = enter_dispatch();
    if !state.frame_owned(frame.cast())
        || !super::application_fault::classify_user_fault(snapshot)
        || state.selected != 0
        || state.pending.is_some()
        || state.waiting.is_none()
        || state.caller_returns != reply_count as u64
        || state.gate_returns != 1
        || state.fault_verified
    {
        fail("write_fault_provenance");
    }
    // Fault RIP/error deliberately use terminal hardware validation, never the
    // normal-return validator: NX targets and protection errors cannot resume.
    unsafe { state.tls.consume_entry(state.identities[0], frame) }
        .unwrap_or_else(|e| fail(e.reason()));
    if !state.tls.kernel_is_clean() || !unsafe { state.cpu.save_current(0) } {
        fail("write_fault_cpu");
    }
    let value = unsafe { ptr::read(frame.cast::<scheduler_frame>()) };
    let nonce = nonce_base ^ state.scenario;
    let expected = match state.scenario {
        0 => (6, 0, 0),
        1 => (14, 7, mapping_base + 0x1f80),
        #[cfg(feature = "source_mapping_zero_test")]
        2 => (14, 21, zero::base),
        #[cfg(not(feature = "source_mapping_zero_test"))]
        2 => (14, 21, mapping_base + 0x2080),
        3 => (14, 7, mapping_base + 0x4080),
        _ => fail("write_fault_scenario"),
    };
    let cr2 = snapshot.fault_address.unwrap_or(0);
    if (snapshot.vector, snapshot.error_code, cr2) != expected
        || snapshot.instruction_pointer
            != mapping_base + state.fault_offsets[state.scenario as usize]
        || snapshot.code_segment != u64::from(descriptors::user_code_selector)
        || snapshot.stack_segment != Some(u64::from(descriptors::user_data_selector))
        || snapshot.stack_pointer != caller_stack_end
        || snapshot.flags & !(1 << 16) != 0x246
        || value.register_14 != nonce ^ post_return_mask
        || value.register_15 != state.scenario
    {
        fail("write_fault_witness");
    }
    state.fault_frame = frame_words(value);
    state.fault_cr2 = cr2;
    state.fault_verified = true;
    state
        .scheduler
        .retire_waiting_veil(&mut state.tasks, &mut state.waiting)
        .unwrap_or_else(|_| fail("write_fault_veil"));
    state.retire_tls(2);
    let transition = state
        .scheduler
        .fault_current(&mut state.tasks, state.identities[0])
        .unwrap_or_else(|_| fail("write_fault_caller"));
    state.retire_tls(0);
    if transition.dispatch().task() != state.identities[1] {
        fail("write_fault_peer");
    }
    let selected = state.select(1);
    Some(leave_dispatch(state, selected).cast())
}

pub(super) fn resume_kernel_after_fault() -> ! {
    fail("write_unexpected_fault_resume")
}

#[inline(never)]
fn enter_lifetime() {
    if !storage_busy.load(Ordering::Acquire)
        || is_active()
        || dispatch_active.load(Ordering::Acquire)
        || interrupts::interrupts_enabled()
    {
        fail("write_enter_phase");
    }
    let pointer = storage.0.get().cast::<runtime>();
    let frame = {
        // SAFETY: Fully initialized stationary BSS; exclusive borrow ends at entry.
        let state = unsafe { &mut *pointer };
        let first = state
            .scheduler
            .start_next(&mut state.tasks)
            .unwrap_or_else(|_| fail("write_start"));
        if first.task() != state.identities[0] || first.context() != scheduler_context::initial {
            fail("write_first_task");
        }
        let frame = state.select(0);
        if active
            .compare_exchange(
                ptr::null_mut(),
                pointer,
                Ordering::Release,
                Ordering::Relaxed,
            )
            .is_err()
        {
            fail("write_publication");
        }
        state.stage(frame);
        if (state.scenario == 0 || zero_proof)
            && !unsafe { interrupts::start_source_write_timer_before_entry() }
        {
            fail("write_timer_rearm");
        }
        frame
    };
    let before_rsp: u64;
    unsafe {
        asm!("mov {}, rsp", out(reg) before_rsp, options(nomem, nostack, preserves_flags));
    }
    // SAFETY: Only raw pointers into stationary retained owners cross guest entry.
    let status =
        unsafe { x86_64_application_enter(frame, ptr::addr_of_mut!((*pointer).kernel_stack)) };
    let after_rsp: u64;
    unsafe {
        asm!("mov {}, rsp", out(reg) after_rsp, options(nomem, nostack, preserves_flags));
    }
    let state = unsafe { &mut *pointer };
    if status != completion_status
        || before_rsp != after_rsp
        || is_active()
        || dispatch_active.load(Ordering::Acquire)
        || paging::read_cr3() != state.kernel_cr3
        || paging::read_cr0() & 8 != state.original_ts
        || interrupts::interrupts_enabled()
        || unsafe { descriptors::selected_privilege_stack_top() } != state.bootstrap_stack
        || !tls_bases_are_zero()
        || !controls_clear()
        || !state.cpu.storage_is_cleared()
        || !state.cpu.linux_entry_is_restored()
        || !state.cpu.linux_entry_storage_is_cleared()
        || state.calls != reply_count as u64
        || state.caller_returns != reply_count as u64
        || state.gate_returns != 1
        || state.write_timer_returns != 1
        || state.timer_queries == 0
        || state.timer_queries > 4096
        || state.write_rejections != 6
        || state.copy_rejections != 2
        || state.boundary_bytes != [0xa5, 0x5a]
        || state.write_ready.is_none()
        || !state.fault_verified
        || state.sequence != 0
        || state.pending.is_some()
        || state.waiting.is_some()
        || state.request != [0; 80]
        || state.execute_bytes != [0; 96]
        || state.terminal != [true; 3]
    {
        fail("write_bootstrap_continuation");
    }
    #[cfg(feature = "source_mapping_zero_test")]
    if !state.zero_copy_verified || state.zero_ready.is_none() {
        fail("zero_bootstrap_continuation");
    }
    unsafe { state.tls.finish() }.unwrap_or_else(|e| fail(e.reason()));
    if !state.tls.storage_is_cleared() {
        fail("write_tls_storage");
    }
}

#[inline(never)]
fn finish_lifetime(allocator: &mut frame_allocator<'_>, initial: frame_accounting) {
    // SAFETY: All guest tasks terminal and dispatch withdrawn; bootstrap root and
    // stack restored. Independent alias and all source/mapping owners still live.
    let state = unsafe { &mut *storage.0.get().cast::<runtime>() };
    state.observation = Some(
        state
            .execution
            .inspect_loader_write(allocator, (&mut state.scratch, &mut state.readback))
            .unwrap_or_else(|_| fail("write_final_readback")),
    );
    unsafe {
        state.execution.release_loader_mapping_storage(
            allocator,
            &mut state.circles,
            &mut state.source,
        )
    };
    for id in state.identities {
        if !state
            .tasks
            .snapshot(id)
            .is_ok_and(|s| matches!(s.state(), task_state::faulted | task_state::exited))
        {
            fail("write_terminal_task");
        }
        state
            .scheduler
            .withdraw_terminal_context(&mut state.circles, &mut state.tasks, id)
            .unwrap_or_else(|_| fail("write_withdraw_context"));
    }
    unsafe {
        state
            .execution
            .finish(allocator, &mut state.tasks, &mut state.circles)
    }
    .unwrap_or_else(|e| fail(e));
    unsafe {
        state
            .source
            .as_mut()
            .unwrap_or_else(|| fail("write_source_missing"))
            .finish(allocator)
    }
    .unwrap_or_else(|e| fail(e.as_str()));
    let scheduler = state
        .scheduler
        .snapshot(&state.tasks)
        .unwrap_or_else(|_| fail("write_final_scheduler"));
    if allocator.accounting() != initial
        || !state
            .source
            .as_ref()
            .is_some_and(source_controller::is_released)
        || state.circles.accounting() != circle_table::new().accounting()
        || state.tasks.active_count() != 0
        || state.tasks.attached_context_count() != 0
        || scheduler.admitted() != 0
        || scheduler.runnable() != 0
        || scheduler.current().is_some()
        || state.scratch.iter().chain(&state.readback).any(|b| *b != 0)
    {
        fail("write_final_ownership");
    }
    state.final_free = allocator.accounting().free;
    storage_busy.store(false, Ordering::Release);
}

fn emit_hex(serial: &mut serial_port, words: &[u64]) {
    for word in words {
        for byte in word.to_le_bytes() {
            let _ = write!(serial, "{byte:02x}");
        }
    }
}

fn emit() {
    // SAFETY: Guest dispatch and cleanup ended; inert diagnostics remain in BSS.
    let state = unsafe { &*storage.0.get().cast::<runtime>() };
    let mut serial = serial_port::com1();
    let scenario = state.scenario;
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.source_mapping_write_test.ready","level":"info","scenario":{scenario},"incarnation":{},"caller_task":{},"caller_generation":{},"veil_task":{},"veil_generation":{},"source_grant":{},"source_bytes":{},"source_fnv64":{},"caller_root":{},"base":{mapping_base}}}"#,
        state.incarnation,
        state.identities[0].task().slot() + 1,
        state.identities[0].task().generation_value(),
        state.identities[2].task().slot() + 1,
        state.identities[2].task().generation_value(),
        source_grant,
        source_length,
        state.binding.fnv64(),
        state.caller_root
    );
    for index in 0..reply_count {
        let _ = write!(
            serial,
            r#"{{"schema":1,"event":"kernel.source_mapping_write_test.reply","level":"info","scenario":{scenario},"sequence":{},"result":{},"correlation_hex":""#,
            index + 1,
            reply_address((index + 1) as u64).unwrap()
        );
        emit_hex(&mut serial, &state.correlations[index]);
        let _ = write!(serial, r#"","frame_before_hex":""#);
        emit_hex(&mut serial, &state.reply_frames[index][0]);
        let _ = write!(serial, r#"","frame_after_hex":""#);
        emit_hex(&mut serial, &state.reply_frames[index][1]);
        let _ = writeln!(serial, r#""}}"#);
    }
    let ready = state
        .write_ready
        .as_ref()
        .unwrap_or_else(|| fail("write_ready_observation"));
    let observed = state
        .observation
        .as_ref()
        .unwrap_or_else(|| fail("write_final_observation"));
    let execute = state
        .ready_observation
        .as_ref()
        .unwrap_or_else(|| fail("write_previous_execute"));
    if execute.creation_sequence != 1
        || execute.sequence != 2
        || execute.creation_correlation != observed.creation_correlation
        || execute.caller_root != observed.caller_root
        || execute.candidate_root != observed.candidate_root
        || execute.base != rx_base
        || execute.byte_length != 4096
        || execute.source_offset != 4096
        || execute.page_count != 1
        || execute.addresses != [mapping_base, rx_base, rx_base + 4096]
        || execute.verified_bytes != source_length
        || execute.source_fnv64 != state.binding.fnv64()
        || execute.destination_fnv64 != state.binding.fnv64()
        || ready.mutation_epoch != observed.mutation_epoch
        || ready.correlation != observed.correlation
        || ready.creation_correlation != observed.creation_correlation
        || ready.execute_correlation != observed.execute_correlation
        || observed.execute_epoch != execute.mutation_epoch
        || observed.execute_correlation != execute.correlation
        || ready.verified_bytes != source_length
        || observed.verified_bytes != source_length
        || ready.source_fnv64 != state.binding.fnv64()
        || observed.source_fnv64 != state.binding.fnv64()
        || ready.destination_fnv64 != state.binding.fnv64()
        || observed.caller_root != state.caller_root
        || observed.addresses
            != [
                mapping_base,
                rx_base,
                rw_base,
                rw_base + 4096,
                rw_base + rw_length,
            ]
    {
        fail("write_observation_identity");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.source_mapping_write_test.write","level":"info","scenario":{scenario},"creation_sequence":{},"execute_sequence":{},"sequence":{},"execute_epoch":{},"epoch":{},"caller_root":{},"candidate_root":{},"base":{},"byte_length":{},"source_offset":{},"confirmed_pages":{},"invalidations":2,"committed":true,"verified_bytes":{},"immutable_bytes":{},"mutable_bytes":{},"source_fnv64":{},"ready_destination_fnv64":{},"destination_fnv64":{},"creation_correlation_hex":""#,
        observed.creation_sequence,
        observed.execute_sequence,
        observed.sequence,
        observed.execute_epoch,
        observed.mutation_epoch,
        observed.caller_root,
        observed.candidate_root,
        observed.base,
        observed.byte_length,
        observed.source_offset,
        observed.page_count,
        observed.verified_bytes,
        observed.immutable_bytes,
        observed.mutable_bytes,
        observed.source_fnv64,
        ready.destination_fnv64,
        observed.destination_fnv64
    );
    emit_hex(&mut serial, &observed.creation_correlation);
    let _ = write!(serial, r#"","execute_correlation_hex":""#);
    emit_hex(&mut serial, &observed.execute_correlation);
    let _ = write!(serial, r#"","correlation_hex":""#);
    emit_hex(&mut serial, &observed.correlation);
    let _ = write!(serial, r#"","addresses_hex":""#);
    emit_hex(&mut serial, &observed.addresses);
    let _ = write!(serial, r#"","paths_ready_hex":""#);
    for path in &ready.paths {
        emit_hex(&mut serial, path);
    }
    let _ = write!(serial, r#"","paths_terminal_hex":""#);
    for path in &observed.paths {
        emit_hex(&mut serial, path);
    }
    let _ = writeln!(serial, r#""}}"#);
    #[cfg(feature = "source_mapping_zero_test")]
    state.emit_zero(&mut serial, observed);
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.source_mapping_write_test.timer","level":"info","scenario":{scenario},"returns":1,"queries":{},"instruction_pointer":{},"frame_before_hex":""#,
        state.timer_queries, state.timer_frames[0][17]
    );
    emit_hex(&mut serial, &state.timer_frames[0]);
    let _ = write!(serial, r#"","frame_after_hex":""#);
    emit_hex(&mut serial, &state.timer_frames[1]);
    let _ = writeln!(serial, r#""}}"#);
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.source_mapping_write_test.gate","level":"info","scenario":{scenario},"nonce":{},"site":{},"instruction_pointer":{},"frame_before_hex":""#,
        nonce_base ^ scenario,
        mapping_base + state.gate_offsets[scenario as usize] - 2,
        mapping_base + state.gate_offsets[scenario as usize]
    );
    emit_hex(&mut serial, &state.gate_frames[0]);
    let _ = write!(serial, r#"","frame_after_hex":""#);
    emit_hex(&mut serial, &state.gate_frames[1]);
    let _ = writeln!(serial, r#""}}"#);
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.source_mapping_write_test.fault","level":"info","scenario":{scenario},"vector":{},"error_code":{},"instruction_pointer":{},"cr2":{},"frame_hex":""#,
        state.fault_frame[15], state.fault_frame[16], state.fault_frame[17], state.fault_cr2
    );
    emit_hex(&mut serial, &state.fault_frame);
    let _ = writeln!(serial, r#""}}"#);
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.source_mapping_write_test.passed","level":"info","scenario":{scenario},"gate_returns":1,"caller_returns":{reply_count},"write_rejections":6,"copy_rejections":2,"first_byte":165,"last_byte":90,"peer_survived":true,"source_bytes_preserved":true,"source_cleared":true,"cpu_restored":true,"tls_cleared":true,"resources_restored":true,"initial_free":{},"final_free":{}}}"#,
        state.initial_free, state.final_free
    );
}

pub(super) fn run() -> ! {
    if is_active()
        || dispatch_active.load(Ordering::Acquire)
        || !interrupts::restrict_to_scheduler_timer()
        || interrupts::interrupts_enabled()
        || !tls_bases_are_zero()
        || !controls_clear()
    {
        fail("write_initial_state");
    }
    // SAFETY: Exclusive BSP withdraws the bootstrap framebuffer before user CR3s.
    unsafe { crate::console::withdraw_interrupt_failure_surface() }
        .unwrap_or_else(|| fail("write_framebuffer_withdraw"));
    let scenarios = if zero_proof { 2..3 } else { 0..4 };
    for scenario in scenarios {
        let initial = memory::with_frame_allocator(|allocator| {
            let initial = allocator.accounting();
            initialize(allocator, scenario);
            initial
        })
        .unwrap_or_else(|e| fail(e.reason()));
        enter_lifetime();
        memory::with_frame_allocator(|allocator| finish_lifetime(allocator, initial))
            .unwrap_or_else(|e| fail(e.reason()));
        emit();
    }
    interrupts::disable_external_interrupts();
    if !interrupts::scheduler_interrupts_are_masked() {
        fail("write_final_interrupts");
    }
    super::qemu_exit_success();
    super::halt_forever()
}

pub(super) fn fail(reason: &'static str) -> ! {
    interrupts::disable_external_interrupts();
    let _ = writeln!(
        serial_port::com1(),
        r#"{{"schema":1,"event":"kernel.source_mapping_write_test.failed","level":"fatal","reason":"{reason}"}}"#
    );
    super::qemu_exit_failure();
    super::halt_forever()
}
