//! Resume one unchanged interpreter through three supervised userspace replies.
//! ELF interpretation and Linux operation policy remain outside this module.
use super::application_cpu::{self, x86_64_application_enter, x86_64_application_resume_kernel};
use super::linux_loader_plan::native_plan;
use super::linux_loader_reply::{
    caller_read, caller_read_capacity, caller_read_phase, completion, frame_words, returned_frame,
};
use super::linux_loader_source::source_controller;
use super::owned_execution::{owned_execution_group, tls_bases_are_zero, user_stack_top};
use super::scheduler_test::{scheduler_frame, user_return_fields_are_valid_within_stack};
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
use anomalous_veil_protocol::source_read::{source_binding, source_request};
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use core::{arch::asm, cell::UnsafeCell, fmt::Write, ptr};

const completion_status: u64 = 0x4c45;
const max_entries: u64 = 10000;
const file_binding_offset: usize = 136;
const file_report_address: u64 = 0x8000b0;
const file_source_name: &[u8] = b"opt/anomalous/linux-loader-file-source";
const file_source_limit: u64 = 8 * 1024 * 1024;
const fnv_offset: u64 = 0xcbf29ce484222325;
const fnv_prime: u64 = 0x100000001b3;
static active: AtomicPtr<runtime> = AtomicPtr::new(ptr::null_mut());
static dispatch_active: AtomicBool = AtomicBool::new(false);
static storage_busy: AtomicBool = AtomicBool::new(false);
struct retained<T>(UnsafeCell<core::mem::MaybeUninit<T>>);
// SAFETY: Sole BSP, IF/NMI excluded; storage is exclusively reserved until
// terminal cleanup. No owner moves after any hardware state is installed.
unsafe impl<T> Sync for retained<T> {}
static storage: retained<runtime> = retained(UnsafeCell::new(core::mem::MaybeUninit::uninit()));
static plan_storage: retained<native_plan> =
    retained(UnsafeCell::new(core::mem::MaybeUninit::uninit()));

unsafe extern "C" {
    fn x86_64_native_application_gate_entry();
    static x86_64_linux_loader_entry_plan_start: u8;
    static x86_64_linux_loader_entry_plan_end: u8;
    static x86_64_linux_loader_entry_payload_start: u8;
    static x86_64_linux_loader_entry_payload_end: u8;
    static x86_64_linux_loader_entry_data_start: u8;
    static x86_64_linux_loader_entry_data_end: u8;
    static kernel_rodata_start: u8;
    static kernel_rodata_end: u8;
}
macro_rules! address {
    ($symbol:ident) => {{
        let result: u64;
        // SAFETY: Materialize a linker address without dereferencing it.
        unsafe { asm!("lea {out}, [rip + {symbol}]", out = out(reg) result,
            symbol = sym $symbol, options(nomem, nostack, preserves_flags)); }
        result
    }};
}

#[derive(Clone, Copy, Default)]
struct boundary {
    sequence: u64,
    number: u64,
    arguments: [u64; 6],
    instruction_pointer: u64,
    stack_pointer: u64,
    rcx: u64,
    r11: u64,
    fs_base: u64,
    result_bits: u64,
}
// A transcript work budget for this removable proof, not a pathname limit.
const copy_journal_capacity: usize = 256;
#[derive(Clone, Copy)]
struct copy_observation {
    attempts: u64,
    successes: u64,
    rejections: u64,
    sequence: u64,
    address: u64,
    length: usize,
    bytes: [u8; copy_journal_capacity],
}
impl copy_observation {
    fn clear(&mut self) {
        for byte in &mut self.bytes {
            // SAFETY: Exclusive retained diagnostic journal, not caller memory.
            unsafe { ptr::write_volatile(byte, 0) };
        }
        self.attempts = 0;
        self.successes = 0;
        self.rejections = 0;
        self.sequence = 0;
        self.address = 0;
        self.length = 0;
    }
    fn is_clear(&self) -> bool {
        self.attempts == 0
            && self.successes == 0
            && self.rejections == 0
            && self.sequence == 0
            && self.address == 0
            && self.length == 0
            && self.bytes.iter().all(|byte| {
                // SAFETY: Initialized retained bytes; witness the volatile wipe.
                unsafe { ptr::read_volatile(byte) == 0 }
            })
    }
}
// Retain only bounded counters and the guest's consumed-byte report. In
// particular, these observations never enlarge the by-value run_observation.
struct file_copy_observation {
    attempts: u64,
    successes: u64,
    rejections: u64,
    delivered_bytes: u64,
    delivered_fnv64: u64,
    ordered: bool,
    report: [u8; 32],
}
struct runtime {
    circles: circle_table,
    tasks: task_table,
    scheduler: scheduler_table,
    identities: [task_identity; 3],
    execution: owned_execution_group<3>,
    cpu: application_cpu::cpu_session_group<3>,
    tls: task_tls::session_group<3>,
    source: source_controller,
    file_source: source_controller,
    file_binding: source_binding,
    file_copy: file_copy_observation,
    selected: usize,
    started: [bool; 3],
    terminal: [bool; 3],
    pending: Option<scheduler_call_authorization>,
    waiting: Option<scheduler_veil_wait_authorization>,
    request: [u8; 80],
    sequence: u64,
    next_sequence: u64,
    caller_returns: u64,
    calls: u64,
    raw_calls: u64,
    entries: u64,
    returns: u64,
    last_tick: u64,
    boundaries: [boundary; 4],
    reply_frames: [[[u64; 22]; 2]; 3],
    path_copies: [copy_observation; 3],
    terminal_frames: [[u64; 22]; 2],
    copy: copy_observation,
    copy_scratch: [u8; caller_read_capacity],
    kernel_cr3: u64,
    bootstrap_stack: u64,
    kernel_stack: u64,
    original_ts: u64,
}
struct run_observation {
    boundaries: [boundary; 4],
    reply_frames: [[[u64; 22]; 2]; 3],
    path_copies: [copy_observation; 3],
    terminal_frames: [[u64; 22]; 2],
    vendor: &'static str,
    calls: u64,
}

fn additional_controls_clear() -> bool {
    let cr4: u64;
    // SAFETY: Read-only privileged control inspection at CPL0.
    unsafe {
        asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags));
    }
    // This profile owns legacy FP/FS only. CET, user/supervisor protection keys,
    // FSGSBASE, XSAVE and five-level paging are not admitted implicitly by CPUID.
    cr4 & ((1 << 12) | (1 << 16) | (1 << 18) | (1 << 22) | (1 << 23) | (1 << 24)) == 0
}

fn linked_span(start: u64, end: u64, limit: u64) -> &'static [u8] {
    if start < address!(kernel_rodata_start)
        || end > address!(kernel_rodata_end)
        || end <= start
        || end - start > limit
    {
        fail("loader_linked_span");
    }
    // SAFETY: Complete immutable linked rodata, retained for the kernel lifetime.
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
            && additional_controls_clear()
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
        let Ok(snapshot) = self.tasks.snapshot(self.identities[self.selected]) else {
            return false;
        };
        // SAFETY: Complete retained frame authenticated above.
        let value = unsafe { ptr::read(frame) };
        user_return_fields_are_valid_within_stack(value, snapshot.bounds())
            && self
                .execution
                .admission(self.selected)
                .is_ok_and(|a| a.accepts_return(value.instruction_pointer, value.stack_pointer))
            && value.flags & !0x25_0fd7 == 0
            && (!self.started[self.selected] || value.flags & 0x202 == 0x202)
    }
    fn select(&mut self, index: usize) -> *mut scheduler_frame {
        // SAFETY: Prior CPU image saved; all retained roots/stacks remain owned.
        unsafe { self.execution.select(index) }.unwrap_or_else(|e| fail(e));
        let stack = self
            .execution
            .transition_stack_top(index)
            .unwrap_or_else(|e| fail(e));
        if !unsafe { self.cpu.select_linux_entry(stack, index == 0) }
            || !self.cpu.linux_entry_matches(stack, index == 0)
        {
            fail("loader_entry_selection");
        }
        self.selected = index;
        let frame = self.execution.frame(index).unwrap_or_else(|e| fail(e));
        if !self.frame_valid(frame) {
            fail("loader_selected_frame");
        }
        frame
    }
    fn capture(&mut self, frame: *const scheduler_frame) {
        if !self.frame_valid(frame) {
            fail("loader_capture_frame");
        }
        // SAFETY: Exact current task/root/TSS/frame authenticated above. Assembly
        // already captured FS and cleared all kernel segment bases.
        unsafe {
            self.tls
                .consume_entry(self.identities[self.selected], frame)
        }
        .unwrap_or_else(|e| fail(e.reason()));
        if !self.tls.kernel_is_clean() || !unsafe { self.cpu.save_current(self.selected) } {
            fail("loader_capture_cpu");
        }
        self.entries += 1;
        if self.entries >= max_entries {
            fail("loader_entry_budget");
        }
    }
    fn stage(&mut self, frame: *const scheduler_frame) {
        if !self.frame_valid(frame) {
            fail("loader_return_frame");
        }
        // SAFETY: Destination retained root/TSS/frame and task identity agree.
        unsafe { self.tls.stage_return(self.identities[self.selected], frame) }
            .unwrap_or_else(|e| fail(e.reason()));
        if !unsafe { self.cpu.restore_task(self.selected) } {
            fail("loader_return_cpu");
        }
        self.returns += 1;
    }
    fn authenticated_request(&self, sequence: u64) -> bool {
        self.selected == 2
            && sequence != 0
            && sequence == self.sequence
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
    fn scratch_is_clear(&self) -> bool {
        self.copy_scratch.iter().all(|byte| {
            // SAFETY: Initialized exclusively retained scratch; witness wipe.
            unsafe { ptr::read_volatile(byte) == 0 }
        })
    }
    fn clear_scratch(&mut self) {
        for byte in &mut self.copy_scratch {
            // SAFETY: Exclusive initialized BSS scratch, including error paths.
            unsafe { ptr::write_volatile(byte, 0) };
        }
    }
    fn read_file_source(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        if (self.raw_calls, self.caller_returns) != (4, 3)
            || !self.authenticated_request(self.sequence)
            || !self.scratch_is_clear()
        {
            fail("loader_file_read_phase");
        }
        let frame = self.execution.frame(0).unwrap_or_else(|e| fail(e));
        if !self.execution.frame_owned(0, frame) {
            fail("loader_file_read_frame");
        }
        // SAFETY: The sealed blocked caller and retained supervisor frame were
        // authenticated above. No task, mapping or pending authority can change
        // during this IF-clear source/copy interval.
        let before = frame_words(unsafe { ptr::read(frame) });
        if self.terminal_frames[0] != before {
            fail("loader_file_read_pending_frame");
        }
        let request = self.request;
        let sequence = self.sequence;
        let pending_sequence = self.pending.as_ref().unwrap().sequence();
        self.file_copy.attempts += 1;
        let reply = self.copy_file_source(value);
        self.clear_scratch();
        if !self.scratch_is_clear()
            || !self.authenticated_request(sequence)
            || self.sequence != sequence
            || self.request != request
            || self.waiting.is_some()
            || self.pending.as_ref().unwrap().sequence() != pending_sequence
            || frame_words(unsafe { ptr::read(frame) }) != before
        {
            fail("loader_file_read_effect");
        }
        if reply.0 == 0 {
            self.file_copy.successes += 1;
        } else {
            self.file_copy.rejections += 1;
        }
        reply
    }
    fn copy_file_source(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        let read = match source_request::decode(
            self.sequence,
            self.file_binding,
            [
                value.destination_index,
                value.source_index,
                value.data,
                value.register_10,
                value.register_8,
                value.register_9,
            ],
        ) {
            Ok(read) => read,
            Err(status) => return (status as u64, 0, 0),
        };
        let Some(delivered_bytes) = self
            .file_copy
            .delivered_bytes
            .checked_add(read.length as u64)
        else {
            return (4, 0, 0);
        };
        // Preflight the entire current veil destination before any source I/O.
        // A later copy repeats these checks; this is not durable permission.
        if self
            .execution
            .preflight_to_user(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                self.identities[2],
                read.destination,
                read.length,
            )
            .is_err()
        {
            return (3, 0, 0);
        }
        let reader = self
            .file_source
            .reader()
            .unwrap_or_else(|e| fail(e.as_str()));
        // SAFETY: Sole BSP, IF/NMI excluded. This sealed independent source
        // remains retained; the execution owner's alias is already live. The
        // initialized supervisor BSS scratch is disjoint from every source and
        // task lease, and is wiped before any return, including read failures.
        if unsafe {
            self.execution.read_loader_source(
                &reader,
                read.offset,
                &mut self.copy_scratch[..read.length],
            )
        }
        .is_err()
        {
            return (3, 0, 0);
        }
        if self
            .execution
            .copy_to_user(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                self.identities[2],
                read.destination,
                &self.copy_scratch[..read.length],
            )
            .is_err()
        {
            return (3, 0, 0);
        }
        let expected_length = if self.file_copy.delivered_bytes == 0 {
            self.file_binding.length().min(17)
        } else {
            self.file_binding
                .length()
                .saturating_sub(self.file_copy.delivered_bytes)
                .min(caller_read_capacity as u64)
        };
        self.file_copy.ordered &=
            read.offset == self.file_copy.delivered_bytes && read.length as u64 == expected_length;
        for byte in &self.copy_scratch[..read.length] {
            self.file_copy.delivered_fnv64 =
                (self.file_copy.delivered_fnv64 ^ u64::from(*byte)).wrapping_mul(fnv_prime);
        }
        self.file_copy.delivered_bytes = delivered_bytes;
        (0, read.length as u64, 0)
    }
    fn capture_file_report(&mut self) {
        if !self.authenticated_request(self.sequence)
            || self.file_copy.report != [0; 32]
            || !self.scratch_is_clear()
        {
            fail("loader_file_report_state");
        }
        self.execution
            .copy_from_user(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                self.identities[2],
                file_report_address,
                &mut self.file_copy.report,
            )
            .unwrap_or_else(|_| fail("loader_file_report_copy"));
        let word = |offset| {
            u64::from_le_bytes(
                self.file_copy.report[offset..offset + 8]
                    .try_into()
                    .unwrap(),
            )
        };
        let chunks =
            1 + (self.file_binding.length() - self.file_binding.length().min(17)).div_ceil(4096);
        if &self.file_copy.report[..8] != b"ANFSR001"
            || word(8) != self.file_binding.length()
            || word(16) != self.file_binding.fnv64()
            || word(24) != chunks
            || !self.file_copy.ordered
            || self.file_copy.delivered_bytes != self.file_binding.length()
            || self.file_copy.delivered_fnv64 != self.file_binding.fnv64()
            || self.file_copy.successes != chunks
            || self.file_copy.rejections != 10
            || self.file_copy.attempts != chunks + 10
        {
            fail("loader_file_report_evidence");
        }
    }
    fn read_caller(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        if !caller_read_phase(self.raw_calls, self.caller_returns)
            || !self.authenticated_request(self.sequence)
            || !self.scratch_is_clear()
        {
            fail("loader_copy_phase");
        }
        let frame = self.execution.frame(0).unwrap_or_else(|e| fail(e));
        if !self.execution.frame_owned(0, frame) {
            fail("loader_copy_frame");
        }
        // SAFETY: Exact retained blocked frame authenticated above. Copy APIs
        // cannot retire or replace either task or mapping in this IF-clear span.
        let before = frame_words(unsafe { ptr::read(frame) });
        if self.raw_calls == 4 {
            if self.copy.attempts == 0 {
                if !self.copy.is_clear() || self.terminal_frames != [[0; 22]; 2] {
                    fail("loader_terminal_copy_start");
                }
                self.terminal_frames[0] = before;
            } else if self.terminal_frames[0] != before {
                fail("loader_terminal_copy_frame");
            }
        }
        let request = self.request;
        let sequence = self.sequence;
        self.copy.attempts += 1;
        let reply = self.copy_caller_bytes(value);
        self.clear_scratch();
        if !self.scratch_is_clear()
            || !self.authenticated_request(sequence)
            || self.sequence != sequence
            || self.request != request
            || self.waiting.is_some()
            || frame_words(unsafe { ptr::read(frame) }) != before
        {
            fail("loader_copy_effect");
        }
        if reply.0 == 0 {
            self.copy.successes += 1;
        } else {
            self.copy.rejections += 1;
        }
        reply
    }
    fn copy_caller_bytes(&mut self, value: scheduler_frame) -> (u64, u64, u64) {
        let Ok(read) = caller_read::decode(self.sequence, value) else {
            return (4, 0, 0);
        };
        if !self.authenticated_request(read.sequence)
            || read.length > copy_journal_capacity - self.copy.length
            || (self.copy.length != 0
                && (self.copy.sequence != read.sequence
                    || self.copy.address.checked_add(self.copy.length as u64) != Some(read.source)))
        {
            return (4, 0, 0);
        }
        let authority = self.pending.as_ref().unwrap();
        let result = self
            .execution
            .copy_from_suspended_caller(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                authority,
                read.source,
                &mut self.copy_scratch[..read.length],
            )
            .and_then(|_| {
                self.execution.copy_to_user(
                    &self.tasks,
                    &self.circles,
                    &self.scheduler,
                    self.identities[2],
                    read.destination,
                    &self.copy_scratch[..read.length],
                )
            });
        if result.is_err() {
            return (3, 0, 0);
        }
        if self.copy.length == 0 {
            self.copy.sequence = read.sequence;
            self.copy.address = read.source;
        }
        let end = self.copy.length + read.length;
        self.copy.bytes[self.copy.length..end].copy_from_slice(&self.copy_scratch[..read.length]);
        self.copy.length = end;
        (0, read.length as u64, 0)
    }
    fn retire_tls(&mut self, index: usize) {
        self.tls
            .retire(self.identities[index])
            .unwrap_or_else(|e| fail(e.reason()));
        self.terminal[index] = true;
    }
    fn complete_boundary(
        &mut self,
        frame: *mut scheduler_frame,
        value: scheduler_frame,
    ) -> *mut scheduler_frame {
        // Number/result interpretation belongs to the userspace veil. This
        // native proof admits three effect-free replies and then one retirement.
        let completion =
            completion::decode(self.sequence, self.raw_calls, self.caller_returns, value)
                .unwrap_or_else(|_| fail("loader_completion"));
        if !self.authenticated_request(completion.sequence) {
            fail("loader_completion_authority");
        }
        let caller_frame = self.execution.frame(0).unwrap_or_else(|e| fail(e));
        let veil_frame = self.execution.frame(2).unwrap_or_else(|e| fail(e));
        if !self.execution.frame_owned(0, caller_frame)
            || veil_frame != frame
            || !self.frame_valid(veil_frame)
        {
            fail("loader_reply_frames");
        }
        // SAFETY: Sealed pending caller and exact current veil frame have been
        // authenticated before preparation. Neither mapping can be withdrawn.
        let before = unsafe { ptr::read(caller_frame) };
        if completion.action == 2 {
            let request = self.request;
            let pending_sequence = self.pending.as_ref().unwrap().sequence();
            self.capture_file_report();
            if self.request != request
                || !self.authenticated_request(completion.sequence)
                || self.waiting.is_some()
                || self.pending.as_ref().unwrap().sequence() != pending_sequence
                || frame_words(unsafe { ptr::read(caller_frame) }) != frame_words(before)
            {
                fail("loader_file_report_effect");
            }
            // Native copy evidence only: userspace owns byte interpretation and
            // decides when its pathname read has reached a terminator. Validate
            // the complete suspended frame and fresh journal before consuming
            // the pending authority or starting logical task retirement.
            if self.terminal_frames[0] != frame_words(before)
                || self.terminal_frames[1] != [0; 22]
                || !self.path_copies[2].is_clear()
                || !(1..=copy_journal_capacity).contains(&self.copy.length)
                || self.copy.sequence != completion.sequence
                || self.copy.successes != self.copy.length as u64
                || self.copy.attempts != self.copy.successes + 6
                || self.copy.rejections != 6
                || !self.scratch_is_clear()
            {
                fail("loader_terminal_copy_evidence");
            }
            self.terminal_frames[1] = frame_words(before);
        }
        let expected = returned_frame(before, completion.result_bits);
        let prepared = self
            .scheduler
            .prepare_call_reply(&mut self.tasks, &mut self.pending, &mut self.waiting)
            .unwrap_or_else(|_| fail("loader_reply_prepare"));
        self.execution
            .validate_suspended_caller(
                prepared.tasks(),
                &self.circles,
                prepared.scheduler(),
                prepared.authorization(),
            )
            .unwrap_or_else(|_| fail("loader_reply_caller"));
        if prepared.transition().task() != self.identities[0]
            || prepared.transition().context() != scheduler_context::saved
        {
            fail("loader_reply_task");
        }
        // All validation precedes the infallible scheduler commit. The exact
        // retained frame pointers remain live throughout this IF-clear interval.
        prepared.commit();
        self.boundaries[self.raw_calls as usize - 1].result_bits = completion.result_bits;
        self.sequence = 0;
        self.request.fill(0);
        if completion.action == 0 {
            let reply_index = self.caller_returns as usize;
            self.reply_frames[reply_index][0] = frame_words(before);
            // SAFETY: Only RAX changes in the sealed caller frame. Prepare the
            // suspended veil's successful gate result for its next exact wake.
            unsafe {
                (*caller_frame).accumulator = completion.result_bits;
                (*veil_frame).accumulator = 0;
                (*veil_frame).data = 0;
                (*veil_frame).counter = 0;
                self.reply_frames[reply_index][1] = frame_words(ptr::read(caller_frame));
            }
            if self.reply_frames[reply_index][1] != frame_words(expected) {
                fail("loader_reply_frame_effect");
            }
            // Archive this invocation's observation, then clear active copy
            // state before exposing another caller continuation. A later sealed
            // request must establish its own sequence, address and journal.
            if reply_index == 0 {
                if !self.copy.is_clear() {
                    fail("loader_initial_copy");
                }
            } else {
                if !self.path_copies[reply_index - 1].is_clear() {
                    fail("loader_copy_archive");
                }
                self.path_copies[reply_index - 1] = self.copy;
            }
            self.copy.clear();
            if !self.copy.is_clear() || !self.scratch_is_clear() {
                fail("loader_copy_reset");
            }
            self.caller_returns += 1;
            // Keep the sealed waiting-veil token for the next handoff. Select
            // restores the caller root/TSS/SYSCALL controls; leave_dispatch then
            // stages task FS and restores its eager CPU image before IRET.
            return self.select(0);
        }
        self.path_copies[2] = self.copy;
        self.copy.clear();
        if !self.copy.is_clear() || !self.scratch_is_clear() {
            fail("loader_terminal_copy_reset");
        }
        // Terminal disposition performs no hardware selection or IRET of the
        // caller. It is logically current only for scheduler retirement.
        self.scheduler
            .retire_waiting_veil(&mut self.tasks, &mut self.waiting)
            .unwrap_or_else(|_| fail("loader_retire_veil"));
        self.retire_tls(2);
        let next = self
            .scheduler
            .complete_current_and_dispatch(&mut self.tasks, self.identities[0])
            .unwrap_or_else(|_| fail("loader_retire_caller"));
        self.retire_tls(0);
        if next.dispatch().task() != self.identities[1] {
            fail("loader_retire_peer");
        }
        self.select(1)
    }
    fn finish(&mut self) -> ! {
        self.scheduler
            .complete_current(&mut self.tasks, self.identities[1])
            .unwrap_or_else(|_| fail("loader_finish_peer"));
        self.retire_tls(1);
        // SAFETY: Terminal tasks retain mappings; no user state is live in CPU.
        unsafe { self.execution.restore_bootstrap() }.unwrap_or_else(|e| fail(e));
        if paging::read_cr3() != self.kernel_cr3
            || unsafe { descriptors::selected_privilege_stack_top() } != self.bootstrap_stack
            || self.kernel_stack == 0
            || !unsafe { self.cpu.finish() }
        {
            fail("loader_bootstrap_restore");
        }
        let stack = self.kernel_stack;
        active.store(ptr::null_mut(), Ordering::Release);
        dispatch_active.store(false, Ordering::Release);
        // SAFETY: Exact suspended bootstrap continuation and restored CPU/root.
        unsafe { x86_64_application_resume_kernel(completion_status, stack) }
    }
}

#[inline(never)]
fn initialize(allocator: &mut frame_allocator<'_>, plan: &native_plan) -> &'static mut runtime {
    if storage_busy.swap(true, Ordering::AcqRel) {
        fail("loader_storage_busy");
    }
    let pointer = storage.0.get().cast::<runtime>();
    let native_rx = linked_span(
        address!(x86_64_linux_loader_entry_payload_start),
        address!(x86_64_linux_loader_entry_payload_end),
        32768,
    );
    let native_rw = linked_span(
        address!(x86_64_linux_loader_entry_data_start),
        address!(x86_64_linux_loader_entry_data_end),
        8192,
    );
    let file_binding = source_binding::decode(
        native_rw
            .get(file_binding_offset..file_binding_offset + 32)
            .unwrap_or_else(|| fail("loader_file_binding_extent")),
    )
    .unwrap_or_else(|_| fail("loader_file_binding"));
    // SAFETY: Exclusive BSS; every field is initialized before a runtime
    // reference exists. CPU/source/launch owners never move after activation.
    unsafe {
        ptr::addr_of_mut!((*pointer).circles).write(circle_table::new_multi_region());
        ptr::addr_of_mut!((*pointer).tasks).write(task_table::new());
        ptr::addr_of_mut!((*pointer).scheduler).write(scheduler_table::new(3).unwrap());
        ptr::addr_of_mut!((*pointer).execution).write(owned_execution_group::new());
        ptr::addr_of_mut!((*pointer).cpu).write(application_cpu::cpu_session_group::new());
        ptr::addr_of_mut!((*pointer).tls).write(task_tls::session_group::new());
        ptr::addr_of_mut!((*pointer).source).write(
            source_controller::new(0x4c450001, plan.source_length, plan.source_fnv64)
                .unwrap_or_else(|e| fail(e.as_str())),
        );
        ptr::addr_of_mut!((*pointer).file_source).write(
            source_controller::new_configured(
                file_binding.grant(),
                file_binding.length(),
                file_binding.fnv64(),
                file_source_name,
                file_source_limit,
            )
            .unwrap_or_else(|e| fail(e.as_str())),
        );
        ptr::addr_of_mut!((*pointer).file_binding).write(file_binding);
        ptr::addr_of_mut!((*pointer).file_copy).write(file_copy_observation {
            attempts: 0,
            successes: 0,
            rejections: 0,
            delivered_bytes: 0,
            delivered_fnv64: fnv_offset,
            ordered: true,
            report: [0; 32],
        });
        ptr::addr_of_mut!((*pointer).selected).write(0);
        ptr::addr_of_mut!((*pointer).started).write([true, false, false]);
        ptr::addr_of_mut!((*pointer).terminal).write([false; 3]);
        ptr::addr_of_mut!((*pointer).pending).write(None);
        ptr::addr_of_mut!((*pointer).waiting).write(None);
        ptr::addr_of_mut!((*pointer).request).write([0; 80]);
        ptr::addr_of_mut!((*pointer).sequence).write(0);
        ptr::addr_of_mut!((*pointer).next_sequence).write(1);
        ptr::addr_of_mut!((*pointer).caller_returns).write(0);
        ptr::addr_of_mut!((*pointer).calls).write(0);
        ptr::addr_of_mut!((*pointer).raw_calls).write(0);
        ptr::addr_of_mut!((*pointer).entries).write(0);
        ptr::addr_of_mut!((*pointer).returns).write(0);
        ptr::addr_of_mut!((*pointer).last_tick).write(0);
        ptr::addr_of_mut!((*pointer).boundaries).write([boundary::default(); 4]);
        ptr::addr_of_mut!((*pointer).reply_frames).write([[[0; 22]; 2]; 3]);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).path_copies), 0, 1);
        ptr::addr_of_mut!((*pointer).terminal_frames).write([[0; 22]; 2]);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).copy), 0, 1);
        ptr::write_bytes(ptr::addr_of_mut!((*pointer).copy_scratch), 0, 1);
        ptr::addr_of_mut!((*pointer).kernel_cr3).write(paging::read_cr3());
        ptr::addr_of_mut!((*pointer).bootstrap_stack)
            .write(descriptors::selected_privilege_stack_top());
        ptr::addr_of_mut!((*pointer).kernel_stack).write(0);
        ptr::addr_of_mut!((*pointer).original_ts).write(paging::read_cr0() & 8);
        let cpu = &mut *ptr::addr_of_mut!((*pointer).cpu);
        cpu.prepare_linux().unwrap_or_else(|e| fail(e));
        let source = &mut *ptr::addr_of_mut!((*pointer).source);
        let file_source = &mut *ptr::addr_of_mut!((*pointer).file_source);
        if let Err(error) = source.import(allocator) {
            source
                .finish(allocator)
                .unwrap_or_else(|e| fail(e.as_str()));
            file_source
                .finish(allocator)
                .unwrap_or_else(|e| fail(e.as_str()));
            if !cpu.finish() {
                fail("loader_import_cpu_restore");
            }
            fail(error.as_str());
        }
        if !source.is_ready()
            || source.length() != plan.source_length
            || source.observed_fnv64() != plan.source_fnv64
            || source.chunks() != plan.source_length.div_ceil(4096)
        {
            fail("loader_source_binding");
        }
        if let Err(error) = file_source.import(allocator) {
            file_source
                .finish(allocator)
                .unwrap_or_else(|e| fail(e.as_str()));
            source
                .finish(allocator)
                .unwrap_or_else(|e| fail(e.as_str()));
            if !cpu.finish() {
                fail("loader_file_import_cpu_restore");
            }
            fail(error.as_str());
        }
        if !file_source.is_ready()
            || file_source.length() != file_binding.length()
            || file_source.observed_fnv64() != file_binding.fnv64()
            || file_source.chunks() != file_binding.length().div_ceil(4096)
        {
            fail("loader_file_source_binding");
        }
        let execution = &mut *ptr::addr_of_mut!((*pointer).execution);
        let circles = &mut *ptr::addr_of_mut!((*pointer).circles);
        let tasks = &mut *ptr::addr_of_mut!((*pointer).tasks);
        let image = plan
            .image(source.reader().unwrap_or_else(|e| fail(e.as_str())))
            .unwrap_or_else(|_| fail("loader_source_plan"));
        let native = (
            (native_rx.as_ptr() as u64, native_rx.len() as u64),
            (native_rw.as_ptr() as u64, native_rw.len() as u64),
        );
        if let Err(error) = execution.prepare_loader_entry(allocator, circles, image, [native; 2]) {
            execution
                .finish(allocator, tasks, circles)
                .unwrap_or_else(|e| fail(e));
            file_source
                .finish(allocator)
                .unwrap_or_else(|e| fail(e.as_str()));
            source
                .finish(allocator)
                .unwrap_or_else(|e| fail(e.as_str()));
            if !cpu.finish() {
                fail("loader_prepare_cpu_restore");
            }
            fail(error);
        }
        for index in 1..3 {
            execution
                .write_data(index, 0, index as u64)
                .unwrap_or_else(|e| fail(e));
        }
        let identities = core::array::from_fn(|index| {
            execution
                .commit(index, tasks, circles, 601 + index as u64)
                .unwrap_or_else(|e| fail(e))
        });
        ptr::addr_of_mut!((*pointer).identities).write(identities);
        let frame = execution.frame(0).unwrap_or_else(|e| fail(e));
        (*frame).flags = 0x202;
        (*frame).data = 0;
        (*frame).frame_pointer = 0;
        &mut *pointer
    }
}

#[inline(never)]
fn run_owned(
    allocator: &mut frame_allocator<'_>,
    plan: &native_plan,
    initial: frame_accounting,
) -> run_observation {
    let state = initialize(allocator, plan);
    for id in state.identities {
        state
            .scheduler
            .admit(&mut state.circles, &mut state.tasks, id)
            .unwrap_or_else(|_| fail("loader_admit"));
    }
    // SAFETY: All retained owners are initialized at their final BSS addresses.
    unsafe { state.execution.activate(allocator) }.unwrap_or_else(|e| fail(e));
    let source_pages =
        (plan.source_length.div_ceil(4096) + state.file_binding.length().div_ceil(4096)) as usize;
    let live = allocator.accounting();
    if live.free.checked_add(152 + source_pages) != Some(initial.free)
        || live.data_owned != initial.data_owned + 124 + source_pages
        || live.table_owned != initial.table_owned + 28
        || live.active_leases != initial.active_leases + 23
        || live.bound_leases != initial.bound_leases + 23
    {
        fail("loader_live_ownership");
    }
    unsafe { state.tls.prepare(state.identities) }.unwrap_or_else(|e| fail(e.reason()));
    if (0..3).any(|index| {
        !state
            .cpu
            .task_image(index)
            .is_some_and(|i| i.is_initial_clean())
    }) {
        fail("loader_initial_cpu_images");
    }
    let first = state
        .scheduler
        .start_next(&mut state.tasks)
        .unwrap_or_else(|_| fail("loader_start"));
    if first.task() != state.identities[0] || first.context() != scheduler_context::initial {
        fail("loader_first_task");
    }
    let frame = state.select(0);
    let pointer = ptr::from_mut(&mut *state);
    if active
        .compare_exchange(
            ptr::null_mut(),
            pointer,
            Ordering::Release,
            Ordering::Relaxed,
        )
        .is_err()
    {
        fail("loader_publication");
    }
    // SAFETY: One shot after slow preparation, no user has executed yet.
    if !unsafe { interrupts::rearm_multi_region_timer_before_entry() } {
        fail("loader_timer_rearm");
    }
    let status = unsafe {
        (*pointer).stage(frame);
        x86_64_application_enter(frame, ptr::addr_of_mut!((*pointer).kernel_stack))
    };
    // SAFETY: Terminal bootstrap continuation retains all task mappings.
    unsafe { state.tls.finish() }.unwrap_or_else(|e| fail(e.reason()));
    if status != completion_status
        || is_active()
        || dispatch_active.load(Ordering::Acquire)
        || paging::read_cr3() != state.kernel_cr3
        || paging::read_cr0() & 8 != state.original_ts
        || unsafe { descriptors::selected_privilege_stack_top() } != state.bootstrap_stack
        || interrupts::interrupts_enabled()
        || !tls_bases_are_zero()
        || !additional_controls_clear()
        || !state.tls.storage_is_cleared()
        || !state.cpu.storage_is_cleared()
        || !state.cpu.linux_entry_is_restored()
        || !state.cpu.linux_entry_storage_is_cleared()
        || state.terminal != [true; 3]
        || state.started != [true; 3]
        || state.pending.is_some()
        || state.waiting.is_some()
        || state.sequence != 0
        || state.request.iter().any(|b| *b != 0)
        || state.raw_calls != 4
        || state.caller_returns != 3
        || state.next_sequence != 5
        || state.calls != 65 + state.path_copies[2].length as u64 + state.file_copy.attempts
        || state.path_copies[0].attempts != 25
        || state.path_copies[0].successes != 19
        || state.path_copies[0].rejections != 6
        || state.path_copies[0].sequence != 2
        || state.path_copies[0].length != 19
        || state.path_copies[1].attempts != 23
        || state.path_copies[1].successes != 17
        || state.path_copies[1].rejections != 6
        || state.path_copies[1].sequence != 3
        || state.path_copies[1].length != 17
        || !(1..=copy_journal_capacity).contains(&state.path_copies[2].length)
        || state.path_copies[2].sequence != 4
        || state.path_copies[2].successes != state.path_copies[2].length as u64
        || state.path_copies[2].attempts != state.path_copies[2].successes + 6
        || state.path_copies[2].rejections != 6
        || state.terminal_frames[0] != state.terminal_frames[1]
        || !state.copy.is_clear()
        || !state.scratch_is_clear()
        || state.entries != state.returns
    {
        fail("loader_continuation");
    }
    for id in state.identities {
        if !state
            .tasks
            .snapshot(id)
            .is_ok_and(|s| s.state() == task_state::exited)
        {
            fail("loader_terminal_state");
        }
        state
            .scheduler
            .withdraw_terminal_context(&mut state.circles, &mut state.tasks, id)
            .unwrap_or_else(|_| fail("loader_withdraw"));
    }
    unsafe {
        state
            .execution
            .finish(allocator, &mut state.tasks, &mut state.circles)
    }
    .unwrap_or_else(|e| fail(e));
    unsafe { state.file_source.finish(allocator) }.unwrap_or_else(|e| fail(e.as_str()));
    unsafe { state.source.finish(allocator) }.unwrap_or_else(|e| fail(e.as_str()));
    let scheduler = state
        .scheduler
        .snapshot(&state.tasks)
        .unwrap_or_else(|_| fail("loader_final_scheduler"));
    if allocator.accounting() != initial
        || !state.source.is_released()
        || !state.file_source.is_released()
        || state.circles.accounting() != circle_table::new().accounting()
        || state.tasks.active_count() != 0
        || state.tasks.attached_context_count() != 0
        || scheduler.admitted() != 0
        || scheduler.runnable() != 0
        || scheduler.current().is_some()
    {
        fail("loader_final_ownership");
    }
    let result = run_observation {
        boundaries: state.boundaries,
        reply_frames: state.reply_frames,
        path_copies: state.path_copies,
        terminal_frames: state.terminal_frames,
        vendor: state.cpu.cpu_vendor(),
        calls: state.calls,
    };
    for copy in &mut state.path_copies {
        // Retired run's private diagnostic copies; result owns its snapshots.
        copy.clear();
        if !copy.is_clear() {
            fail("loader_copy_retirement");
        }
    }
    storage_busy.store(false, Ordering::Release);
    result
}

pub(super) fn install_gate() -> bool {
    // SAFETY: Exclusive one-shot exception initialization.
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
pub(super) fn is_active() -> bool {
    !active.load(Ordering::Acquire).is_null()
}
pub(super) fn user_frame_valid(frame: *const interrupts::interrupt_frame) -> bool {
    let pointer = active.load(Ordering::Acquire);
    // SAFETY: Published storage outlives every IF-clear handler.
    !pointer.is_null() && unsafe { (&*pointer).frame_valid(frame.cast()) }
}
fn enter_dispatch() -> &'static mut runtime {
    if dispatch_active.swap(true, Ordering::AcqRel) || interrupts::interrupts_enabled() {
        fail("loader_reentry");
    }
    let pointer = active.load(Ordering::Acquire);
    if pointer.is_null() {
        fail("loader_inactive");
    }
    // SAFETY: Exclusive serialized handler borrows the stable retained state.
    unsafe { &mut *pointer }
}
fn leave_dispatch(state: &mut runtime, frame: *mut scheduler_frame) -> *mut scheduler_frame {
    state.stage(frame);
    dispatch_active.store(false, Ordering::Release);
    frame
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
        fail("loader_timer");
    }
    state.last_tick = observed.tick();
    Some(leave_dispatch(state, frame.cast()).cast())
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
        || state.raw_calls >= 4
        || state.raw_calls != state.caller_returns
        || !state.copy.is_clear()
        || !state.scratch_is_clear()
    {
        fail("loader_raw_state");
    }
    // SAFETY: capture authenticated the complete frame and saved its CPU state.
    let value = unsafe { ptr::read(frame) };
    if !linux_syscall::entry_frame_matches_hardware(value) {
        fail("loader_raw_hardware");
    }
    let site = value
        .instruction_pointer
        .checked_sub(2)
        .unwrap_or_else(|| fail("loader_syscall_site"));
    let mut bytes = [0; 2];
    state
        .execution
        .copy_from_user(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            state.identities[0],
            site,
            &mut bytes,
        )
        .unwrap_or_else(|_| fail("loader_syscall_copy"));
    if bytes != [0x0f, 0x05] {
        fail("loader_syscall_bytes");
    }
    let arguments = [
        value.destination_index,
        value.source_index,
        value.data,
        value.register_10,
        value.register_8,
        value.register_9,
    ];
    let sequence = state.next_sequence;
    let next_sequence = sequence
        .checked_add(1)
        .filter(|_| sequence != 0)
        .unwrap_or_else(|| fail("loader_request_exhausted"));
    state.boundaries[state.raw_calls as usize] = boundary {
        sequence,
        number: value.accumulator,
        arguments,
        instruction_pointer: value.instruction_pointer,
        stack_pointer: value.stack_pointer,
        rcx: value.counter,
        r11: value.register_11,
        fs_base: state
            .tls
            .get_fs(state.identities[0])
            .unwrap_or_else(|e| fail(e.reason())),
        result_bits: 0,
    };
    // Fresh numeric correlation accompanies, but never replaces, the sealed
    // scheduler owner and exact task generations. No Linux policy is chosen.
    let request = anomalous_veil_protocol::invocation::new(sequence, value.accumulator, arguments)
        .unwrap_or_else(|_| fail("loader_request_geometry"))
        .encode();
    let prepared = state
        .scheduler
        .prepare_call_handoff(
            &mut state.tasks,
            state.identities[0],
            state.identities[2],
            &mut state.waiting,
            &mut state.pending,
        )
        .unwrap_or_else(|_| fail("loader_handoff"));
    if prepared.transition().task() != state.identities[2]
        || prepared.transition().context()
            != if state.raw_calls == 0 {
                scheduler_context::initial
            } else {
                scheduler_context::saved
            }
    {
        fail("loader_handoff_task");
    }
    prepared.commit();
    state.sequence = sequence;
    state.next_sequence = next_sequence;
    state.request = request;
    state.raw_calls += 1;
    let selected = state.select(2);
    leave_dispatch(state, selected)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn x86_64_native_application_gate_dispatch(
    frame: *mut scheduler_frame,
) -> *mut scheduler_frame {
    let state = enter_dispatch();
    state.capture(frame);
    if state.selected == 0 {
        fail("loader_native_gate_from_linux");
    }
    // SAFETY: Authenticated retained frame, no caller-selected kernel pointer.
    let value = unsafe { ptr::read(frame) };
    if value.vector != 0xf4 || value.error_code != 0 {
        fail("loader_gate_vector");
    }
    state.calls += 1;
    let mut reply = (0, 0, 0);
    let selected = match value.accumulator {
        0 => {
            if state.started[state.selected]
                || value.flags != 2
                || value.stack_pointer != user_stack_top
                || !state
                    .cpu
                    .task_image(state.selected)
                    .is_some_and(|i| i.is_initial_clean())
            {
                fail("loader_native_startup");
            }
            state.started[state.selected] = true;
            unsafe {
                (*frame).flags = 0x202;
            }
            reply.1 = state.selected as u64;
            frame
        }
        16 if state.selected == 2 && state.started[2] => {
            if !state.authenticated_request(state.sequence)
                || value.source_index != 80
                || value.data != 0
                || value.register_10 != 0
                || value.register_8 != 0
                || value.register_9 != 0
            {
                fail("loader_request_arguments");
            }
            state
                .execution
                .copy_to_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    state.identities[2],
                    value.destination_index,
                    &state.request,
                )
                .unwrap_or_else(|_| fail("loader_request_copy"));
            reply = (0, state.sequence, 80);
            frame
        }
        20 if state.selected == 2 && state.started[2] => state.complete_boundary(frame, value),
        18 if state.selected == 2 && state.started[2] => {
            reply = state.read_caller(value);
            frame
        }
        23 if state.selected == 2 && state.started[2] => {
            reply = state.read_file_source(value);
            frame
        }
        5 if state.selected == 1 && state.started[1] && state.terminal[0] && state.terminal[2] => {
            if [
                value.destination_index,
                value.source_index,
                value.data,
                value.register_10,
                value.register_8,
                value.register_9,
            ] != [0; 6]
            {
                fail("loader_peer_exit");
            }
            state.finish()
        }
        _ => fail("loader_native_operation"),
    };
    if selected == frame {
        unsafe {
            (*frame).accumulator = reply.0;
            (*frame).data = reply.1;
            (*frame).counter = reply.2;
        }
    }
    leave_dispatch(state, selected)
}

pub(super) fn fault(
    frame: *mut exceptions::exception_frame,
    snapshot: exceptions::exception_snapshot,
) -> Option<*mut exceptions::exception_frame> {
    let state = enter_dispatch();
    if !state.frame_owned(frame.cast()) {
        fail("loader_fault_provenance");
    }
    unsafe {
        state.tls.consume_entry(
            state.identities[state.selected],
            frame.cast::<scheduler_frame>(),
        )
    }
    .unwrap_or_else(|e| fail(e.reason()));
    if !unsafe { state.cpu.save_current(state.selected) } {
        fail("loader_fault_cpu");
    }
    let _ = writeln!(
        serial_port::com1(),
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.fault","level":"error","task":{},"vector":{},"instruction_pointer":{},"stack_pointer":{},"fault_address":{}}}"#,
        state.selected,
        snapshot.vector,
        snapshot.instruction_pointer,
        snapshot.stack_pointer,
        snapshot.fault_address.unwrap_or(0)
    );
    fail("loader_unexpected_user_fault")
}
pub(super) fn resume_kernel_after_fault() -> ! {
    fail("loader_unexpected_fault_resume")
}

pub(super) fn run() -> ! {
    // Boot enters with IF set. The scheduler restriction owns the transition
    // into this proof's exclusive IF-clear preparation interval.
    if is_active()
        || dispatch_active.load(Ordering::Acquire)
        || !interrupts::restrict_to_scheduler_timer()
        || interrupts::interrupts_enabled()
        || !tls_bases_are_zero()
        || !additional_controls_clear()
    {
        fail("loader_initial_state");
    }
    // SAFETY: Sole BSP, IF clear. Withdraw the bootstrap failure renderer before
    // private user roots become active; this proof publishes only serial data.
    unsafe { crate::console::withdraw_interrupt_failure_surface() }
        .unwrap_or_else(|| fail("loader_framebuffer_withdraw"));
    let bytes = linked_span(
        address!(x86_64_linux_loader_entry_plan_start),
        address!(x86_64_linux_loader_entry_plan_end),
        super::linux_loader_plan::encoded_size as u64,
    );
    // SAFETY: Sole one-shot bootstrap initialization before owner publication.
    let plan = unsafe {
        plan_storage
            .0
            .get()
            .cast::<native_plan>()
            .write(native_plan::decode(bytes).unwrap_or_else(|_| fail("loader_plan")));
        &*plan_storage.0.get().cast::<native_plan>()
    };
    let run_observation {
        boundaries,
        reply_frames,
        path_copies,
        terminal_frames,
        vendor,
        calls,
    } = memory::with_frame_allocator(|allocator| {
        let initial = allocator.accounting();
        run_owned(allocator, plan, initial)
    })
    .unwrap_or_else(|e| fail(e.reason()));
    interrupts::disable_external_interrupts();
    if !interrupts::scheduler_interrupts_are_masked() {
        fail("loader_final_interrupts");
    }
    // SAFETY: This one-shot run has withdrawn active dispatch, retired every
    // task and completed all source/alias cleanup. No handler or subsequent run
    // can mutate retained diagnostics while the final transcript is emitted.
    // Borrowing them avoids expanding the stack-heavy by-value run observation.
    let retained_state = unsafe { &*storage.0.get().cast::<runtime>() };
    let file_binding = &retained_state.file_binding;
    let file_copy = &retained_state.file_copy;
    let mut serial = serial_port::com1();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.ready","level":"info","tasks":3,"regions":9,"user_pages":88,"source_bytes":{},"source_fnv64":{},"file_source_bytes":{},"file_source_fnv64":{},"file_source_pages":{},"initial_rip":{},"initial_rsp":{},"main_entry":{},"main_phdr":{},"interpreter_bias":{},"break_start":{},"source_kind":"privileged_fw_cfg","policy":"userspace","cpu":"{}"}}"#,
        plan.source_length,
        plan.source_fnv64,
        file_binding.length(),
        file_binding.fnv64(),
        file_binding.length().div_ceil(4096),
        plan.entry,
        plan.stack_pointer,
        plan.reported_main_entry,
        plan.reported_main_phdr,
        plan.reported_interpreter_bias,
        plan.reported_break,
        vendor
    );
    for (index, boundary) in boundaries.into_iter().enumerate() {
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.boundary","level":"info","sequence":{},"number":{},"arg0":{},"arg1":{},"arg2":{},"arg3":{},"arg4":{},"arg5":{},"instruction_pointer":{},"syscall_instruction":{},"stack_pointer":{},"rcx":{},"r11":{},"fs_base":{},"result_bits":{},"returned_to_caller":{},"linux_exit_observed":false,"syscall_bytes_verified":true}}"#,
            boundary.sequence,
            boundary.number,
            boundary.arguments[0],
            boundary.arguments[1],
            boundary.arguments[2],
            boundary.arguments[3],
            boundary.arguments[4],
            boundary.arguments[5],
            boundary.instruction_pointer,
            boundary.instruction_pointer - 2,
            boundary.stack_pointer,
            boundary.rcx,
            boundary.r11,
            boundary.fs_base,
            boundary.result_bits,
            index < 3
        );
        if index < 3 {
            let _ = write!(
                serial,
                r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.reply","level":"info","sequence":{},"result_bits":{},"frame_before_hex":""#,
                boundary.sequence, boundary.result_bits
            );
            for word in reply_frames[index][0] {
                for byte in word.to_le_bytes() {
                    let _ = write!(serial, "{byte:02x}");
                }
            }
            let _ = write!(serial, r#"","frame_after_hex":""#);
            for word in reply_frames[index][1] {
                for byte in word.to_le_bytes() {
                    let _ = write!(serial, "{byte:02x}");
                }
            }
            if index == 0 {
                let _ = write!(
                    serial,
                    r#"","copy_sequence":0,"copy_address":0,"copy_bytes":0,"copy_hex":""#
                );
            } else {
                let copy = &path_copies[index - 1];
                let _ = write!(
                    serial,
                    r#"","copy_sequence":{},"copy_address":{},"copy_bytes":{},"copy_hex":""#,
                    copy.sequence, copy.address, copy.length
                );
                for byte in &copy.bytes[..copy.length] {
                    let _ = write!(serial, "{byte:02x}");
                }
            }
            let _ = writeln!(serial, r#"","committed":true}}"#);
        }
    }
    let copy = &path_copies[2];
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.terminal_copy","level":"info","sequence":4,"frame_before_hex":""#
    );
    for word in terminal_frames[0] {
        for byte in word.to_le_bytes() {
            let _ = write!(serial, "{byte:02x}");
        }
    }
    let _ = write!(serial, r#"","frame_after_hex":""#);
    for word in terminal_frames[1] {
        for byte in word.to_le_bytes() {
            let _ = write!(serial, "{byte:02x}");
        }
    }
    let _ = write!(
        serial,
        r#"","copy_sequence":{},"copy_address":{},"copy_bytes":{},"copy_hex":""#,
        copy.sequence, copy.address, copy.length
    );
    for byte in &copy.bytes[..copy.length] {
        let _ = write!(serial, "{byte:02x}");
    }
    let _ = writeln!(
        serial,
        r#"","copy_attempts":{},"copy_successes":{},"copy_rejections":{},"pending_preserved":true}}"#,
        copy.attempts, copy.successes, copy.rejections
    );
    let report_word =
        |offset| u64::from_le_bytes(file_copy.report[offset..offset + 8].try_into().unwrap());
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.file_source","level":"info","sequence":4,"grant":{},"source_bytes":{},"source_fnv64":{},"source_pages":{},"attempts":{},"successes":{},"rejections":{},"delivered_bytes":{},"delivered_fnv64":{},"guest_bytes":{},"guest_fnv64":{},"guest_chunks":{},"pending_preserved":true,"scratch_cleared":true,"source_cleared":true}}"#,
        file_binding.grant(),
        file_binding.length(),
        file_binding.fnv64(),
        file_binding.length().div_ceil(4096),
        file_copy.attempts,
        file_copy.successes,
        file_copy.rejections,
        file_copy.delivered_bytes,
        file_copy.delivered_fnv64,
        report_word(8),
        report_word(16),
        report_word(24)
    );
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.passed","level":"info","raw_calls":4,"caller_returns":3,"native_calls":{},"retired_tasks":3,"copy_attempts":{},"copy_successes":{},"copy_rejections":{},"copy_scratch_cleared":true,"copy_journal_cleared":true,"source_cleared":true,"tls_cleared":true,"cpu_restored":true,"resources_restored":true,"request_cleared":true}}"#,
        calls,
        path_copies.iter().map(|copy| copy.attempts).sum::<u64>(),
        path_copies.iter().map(|copy| copy.successes).sum::<u64>(),
        path_copies.iter().map(|copy| copy.rejections).sum::<u64>()
    );
    super::qemu_exit_success();
    super::halt_forever()
}
fn fail(reason: &'static str) -> ! {
    interrupts::disable_external_interrupts();
    let _ = writeln!(
        serial_port::com1(),
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.failed","level":"fatal","reason":"{reason}"}}"#
    );
    super::qemu_exit_failure();
    super::halt_forever()
}
