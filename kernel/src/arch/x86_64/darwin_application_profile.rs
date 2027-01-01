//! One admitted Mach-O caller and one Ny veil in independent user roots.
//! Only the caller owns SYSCALL. The native gate belongs to the veil and can
//! consume only the invocation sealed by the current scheduler (ADR 0259).
use super::application_cpu::{
    cpu_session, x86_64_application_enter, x86_64_application_resume_kernel,
};
use super::darwin_application_fixture::{self as fixture, write_site};
#[cfg(feature = "darwin_discovery_test")]
use super::darwin_discovery as discovery;
#[cfg(feature = "darwin_dynamic_test")]
use super::darwin_dynamic_fixture as dynamic;
use super::darwin_mapping::darwin_stack_top;
use super::owned_execution::{owned_execution, tls_bases_are_zero, user_code_base, user_data_base};
use super::scheduler_test::{scheduler_frame, user_return_fields_are_valid_within_stack};
use super::{descriptors, exceptions, interrupts, linux_syscall, paging};
use crate::circle::circle_table;
use crate::console::serial_port;
use crate::identity::task_identity;
use crate::memory;
use crate::scheduler::{
    scheduler_call_authorization, scheduler_context, scheduler_table,
    scheduler_veil_wait_authorization,
};
use crate::task::{task_state, task_table};
use crate::time::monotonic_instant;
use core::{
    cell::UnsafeCell,
    fmt::Write,
    mem::MaybeUninit,
    ptr,
    sync::atomic::{AtomicBool, AtomicPtr, Ordering},
};

#[cfg(feature = "darwin_discovery_test")]
const reply_capacity: usize = discovery::max_writes;
#[cfg(not(feature = "darwin_discovery_test"))]
const reply_capacity: usize = 2;
const trap_capacity: usize = reply_capacity + 1;
const caller: usize = 0;
const veil: usize = 1;
const completion_status: u64 = 0x4441;
const gate_vector: u64 = 0xf4;
unsafe extern "C" {
    fn x86_64_native_application_gate_entry();
    #[cfg(feature = "darwin_dynamic_test")]
    static anomalous_darwin_library: [u8; dynamic::library_size];
    #[cfg(feature = "darwin_startup_test")]
    static anomalous_darwin_reply: [u8; dynamic::reply_size];
    #[cfg(not(feature = "darwin_discovery_test"))]
    static anomalous_darwin_fixture: [u8; fixture::fixture_size];
    static anomalous_darwin_veil_info: [u64; 4];
    static anomalous_darwin_veil: u8;
    static kernel_rodata_start: u8;
    static kernel_rodata_end: u8;
}

/// Keep each read-back frame with precisely the output committed by that
/// handoff. A refusal cannot acquire the subsequent retry's bytes.
#[derive(Clone, Copy)]
struct write_completion {
    frame: scheduler_frame,
    accepted: usize,
}

#[cfg(all(
    feature = "darwin_runtime_test",
    not(feature = "darwin_discovery_test")
))]
use super::darwin_runtime_fixture::{self as library, observation};
#[cfg(feature = "darwin_discovery_test")]
#[derive(Clone, Copy)]
struct observation {
    errno: u32,
    marker: u64,
    shim_slot: u64,
}

struct runtime {
    #[cfg(feature = "darwin_dynamic_test")]
    targets: [u64; 3],
    #[cfg(feature = "darwin_startup_test")]
    startup: dynamic::startup_info,
    #[cfg(feature = "darwin_runtime_test")]
    observations: [Option<observation>; trap_capacity],
    #[cfg(feature = "darwin_discovery_test")]
    discovered: discovery::selection,
    #[cfg(feature = "darwin_discovery_test")]
    process: Option<discovery::process::receipt>,
    circles: circle_table,
    tasks: task_table,
    scheduler: scheduler_table,
    identities: [task_identity; 2],
    execution: owned_execution,
    cpu: cpu_session,
    selected: usize,
    pending: Option<scheduler_call_authorization>,
    waiting: Option<scheduler_veil_wait_authorization>,
    sites: [u64; 3],
    delivered: bool,
    calls: usize,
    traps: [scheduler_frame; trap_capacity],
    // The next slice is copied just beyond the committed prefix. Only a
    // checked reply advances it. Nothing is printed before both tasks retire.
    committed: usize,
    output: [u8; fixture::output_capacity],
    staged: Option<usize>,
    replies: [Option<write_completion>; reply_capacity],
    status: Option<u64>,
    last_tick: u64,
    kernel_cr3: u64,
    bootstrap_stack: u64,
    kernel_stack: u64,
}

struct retained_storage(UnsafeCell<MaybeUninit<runtime>>);
// SAFETY: One-shot BSP storage. Publication and the non-nesting latch give
// exclusive access to one handler at a time until the bootstrap resumes.
unsafe impl Sync for retained_storage {}
static storage: retained_storage = retained_storage(UnsafeCell::new(MaybeUninit::uninit()));
static active: AtomicPtr<runtime> = AtomicPtr::new(ptr::null_mut());
static dispatch_active: AtomicBool = AtomicBool::new(false);
static started: AtomicBool = AtomicBool::new(false);

pub(super) fn is_active() -> bool {
    !active.load(Ordering::Acquire).is_null()
}

pub(super) fn install_gate() -> bool {
    // SAFETY: The one-shot exception initializer owns the IDT.
    unsafe {
        super::idt::install_gate(
            gate_vector as usize,
            x86_64_native_application_gate_entry as *const () as u64,
            descriptors::kernel_code_selector,
            0,
            super::idt::user_interrupt_gate_attributes,
        )
    }
}

fn fail(reason: &'static str) -> ! {
    interrupts::disable_external_interrupts();
    let _ = writeln!(
        serial_port::com1(),
        r#"{{"schema":1,"event":"kernel.darwin_application_test.failed","level":"fatal","reason":"{reason}"}}"#
    );
    super::qemu_exit_failure();
    super::halt_forever()
}

fn checked<T>(result: Result<T, &'static str>) -> T {
    result.unwrap_or_else(|reason| fail(reason))
}

fn payloads() -> (&'static [u8], &'static [u8], [u64; 3]) {
    // SAFETY: The wrapper supplies four aligned words in immutable
    // linker storage. Validate the variable RX extent
    // before forming a slice over the separately linked Ny payload.
    let [length, request, complete, exit] = unsafe { anomalous_darwin_veil_info };
    let start = ptr::addr_of!(anomalous_darwin_veil) as u64;
    if !(1..=8192).contains(&length)
        || start < ptr::addr_of!(kernel_rodata_start) as u64
        || start
            .checked_add(length)
            .is_none_or(|end| end > ptr::addr_of!(kernel_rodata_end) as u64)
    {
        fail("veil_extent");
    }
    // SAFETY: The checked read-only range outlives this boot.
    let native = unsafe { core::slice::from_raw_parts(start as *const u8, length as usize) };
    #[cfg(not(feature = "darwin_discovery_test"))]
    // SAFETY: The host checks the exact fixed-size, read-only symbol.
    let image = unsafe { &anomalous_darwin_fixture };
    #[cfg(feature = "darwin_discovery_test")]
    // SAFETY: One-shot latch held, sole BSP before task publication. Both
    // interrupts and NMI are excluded while reading the firmware directory.
    let image = checked(unsafe { discovery::provision() });
    let sites = [request, complete, exit];
    for (index, site) in sites.into_iter().enumerate() {
        if !(user_code_base + 7..user_code_base + length).contains(&site) {
            fail("veil_gate_bounds");
        }
        let offset = (site - user_code_base) as usize;
        if native[offset - 7..offset] != [0xb8, index as u8 + 1, 0, 0, 0, 0xcd, 0xf4] {
            fail("veil_gate_encoding");
        }
    }
    (image, native, sites)
}

impl runtime {
    /// Earlier tests make an invalid call first. A returning main starts
    /// directly with stdout. Only the admitted entry code selects the path.
    fn first_write(&self) -> usize {
        #[cfg(feature = "darwin_discovery_test")]
        if self.discovered.main_return.is_some() {
            return 0;
        }
        1
    }

    fn reply_limit(&self) -> usize {
        if self.first_write() == 0 {
            reply_capacity
        } else {
            2
        }
    }

    fn ready_to_exit(&self, replies: usize) -> bool {
        #[cfg(feature = "darwin_discovery_test")]
        if self.discovered.main_return.is_some() {
            return discovery::main_complete(
                replies,
                self.committed,
                self.discovered.message.len(),
            );
        }
        replies == 2 && self.committed == fixture::message.len()
    }

    fn frame_valid(&self, frame: *const scheduler_frame) -> bool {
        let index = self.selected;
        let id = self.identities[index];
        // SAFETY: The sole BSP owns this initialized, reserved TSS.
        let top = unsafe { descriptors::selected_privilege_stack_top() };
        if !self.execution.frame_owned(index, frame)
            || self.execution.root(index).ok() != Some(paging::read_cr3())
            || self.execution.transition_stack_top(index).ok() != Some(top)
            || !self.cpu.controls_are_active()
            || !self.cpu.linux_entry_matches(top, index == caller)
            || !self
                .scheduler
                .snapshot(&self.tasks)
                .is_ok_and(|s| s.current() == Some(id))
        {
            return false;
        }
        let Ok(task) = self.tasks.snapshot(id) else {
            return false;
        };
        // SAFETY: frame_owned proved the exact aligned tail of this task's stack.
        let value = unsafe { ptr::read(frame) };
        #[cfg(feature = "darwin_discovery_test")]
        if index == caller
            && self.process.is_some()
            && !discovery::process::accepts_stack(value.stack_pointer)
        {
            return false;
        }
        task.state() == task_state::running
            && task.context_attached()
            && user_return_fields_are_valid_within_stack(value, task.bounds())
            && value.flags & !0x25_0fd7 == 0
            && value.flags & 0x202 == 0x202
            && self.execution.admission(index).is_ok_and(|plan| {
                plan.accepts_return(value.instruction_pointer, value.stack_pointer)
            })
    }

    fn select(&mut self, index: usize) -> *mut scheduler_frame {
        // SAFETY: Sole BSP with IF clear. The scheduler selected the exact
        // retained launch after capturing any previous user CPU image.
        checked(unsafe { self.execution.select(index) });
        let top = checked(self.execution.transition_stack_top(index));
        // SAFETY: The TSS now names this owner's transition stack.
        if !unsafe { self.cpu.select_linux_entry(top, index == caller) } {
            fail("entry_selection");
        }
        self.selected = index;
        let frame = checked(self.execution.frame(index));
        if !self.frame_valid(frame) {
            fail("selected_frame");
        }
        frame
    }

    fn suspended(&self) -> (*mut scheduler_frame, u64) {
        let auth = self.pending.as_ref().unwrap_or_else(|| fail("no_call"));
        if self.selected != veil
            || auth.caller() != self.identities[caller]
            || auth.veil() != self.identities[veil]
            || self
                .scheduler
                .validate_call_authorization(&self.tasks, auth)
                .is_err()
            || self.scheduler.context(&self.tasks, auth.caller()) != Ok(scheduler_context::saved)
            || !self
                .tasks
                .snapshot(auth.caller())
                .is_ok_and(|t| t.state() == task_state::blocked && t.context_attached())
        {
            fail("call_authority");
        }
        let frame = checked(self.execution.frame(caller));
        // SAFETY: The caller is blocked, with its frame at the retained stack
        // tail. Nothing may have changed since the authenticated SYSCALL.
        if !self.execution.frame_owned(caller, frame)
            || unsafe { ptr::read_volatile(frame) } != self.traps[self.calls - 1]
        {
            fail("blocked_frame");
        }
        (frame, auth.sequence())
    }

    fn finish(&mut self) -> ! {
        // SAFETY: Both tasks are terminal. Keep their mappings and transition
        // stacks until the original bootstrap stack has actually resumed.
        checked(unsafe { self.execution.restore_bootstrap() });
        if paging::read_cr3() != self.kernel_cr3
            || self.kernel_stack == 0
            || unsafe { descriptors::selected_privilege_stack_top() } != self.bootstrap_stack
            || !unsafe { self.cpu.finish() }
        {
            fail("bootstrap_restore");
        }
        let stack = self.kernel_stack;
        active.store(ptr::null_mut(), Ordering::Release);
        dispatch_active.store(false, Ordering::Release);
        // SAFETY: Return only to the saved one-shot kernel continuation.
        unsafe { x86_64_application_resume_kernel(completion_status, stack) }
    }
}

fn capture(frame: *mut scheduler_frame) -> (&'static mut runtime, scheduler_frame) {
    if dispatch_active.swap(true, Ordering::AcqRel) || interrupts::interrupts_enabled() {
        fail("nested_entry");
    }
    let pointer = active.load(Ordering::Acquire);
    if pointer.is_null() {
        fail("no_session");
    }
    // SAFETY: The non-nesting latch exclusively lends this published owner.
    let state = unsafe { &mut *pointer };
    // SAFETY: No user FP instruction may intervene before this capture.
    if !unsafe { state.cpu.save_current(state.selected) } || !state.frame_valid(frame) {
        fail("entry_frame");
    }
    // SAFETY: The selected task's frame is fully resident and authenticated.
    (state, unsafe { ptr::read(frame) })
}

fn resume(state: &mut runtime, frame: *mut scheduler_frame) -> *mut scheduler_frame {
    if !state.frame_valid(frame) {
        fail("resume_frame");
    }
    // SAFETY: Only the admitted task's retained image is restored before IRETQ.
    if !unsafe { state.cpu.restore_task(state.selected) } {
        fail("cpu_restore");
    }
    dispatch_active.store(false, Ordering::Release);
    frame
}

#[unsafe(no_mangle)]
unsafe extern "C" fn x86_64_linux_syscall_dispatch(
    frame: *mut scheduler_frame,
) -> *mut scheduler_frame {
    let (state, value) = capture(frame);
    if state.selected != caller
        || state.pending.is_some()
        || state.staged.is_some()
        || state.delivered
        || !linux_syscall::entry_frame_matches_hardware(value)
    {
        fail("raw_entry");
    }
    let [client, service] = state.identities;
    let mut opcode = [0; 2];
    state
        .execution
        .copy_from_user(
            &state.tasks,
            &state.circles,
            &state.scheduler,
            client,
            value.instruction_pointer - 2,
            &mut opcode,
        )
        .unwrap_or_else(|_| fail("trap_copy"));
    if opcode != [0x0f, 0x05] {
        fail("trap_opcode");
    }
    #[cfg(feature = "darwin_dynamic_test")]
    {
        // Read the actual table under the selected caller root before each
        // handoff, independently of the supervisor's preparation alias.
        #[cfg(feature = "darwin_discovery_test")]
        let (got, count) = (
            state.discovered.plan.client()[0].slot,
            state.discovered.plan.client().len(),
        );
        #[cfg(not(feature = "darwin_discovery_test"))]
        let (got, count) = (dynamic::got, 3);
        let mut table = [0; 24];
        let table = &mut table[..8 * count];
        state
            .execution
            .copy_from_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                client,
                got,
                table,
            )
            .unwrap_or_else(|_| fail("dynamic_table_copy"));
        if table
            .chunks_exact(8)
            .zip(state.targets)
            .any(|(word, target)| word != target.to_le_bytes())
        {
            fail("dynamic_table_changed");
        }
        #[cfg(feature = "darwin_discovery_test")]
        let slots = [
            state.discovered.plan.ny.slot,
            state.discovered.plan.rebase.slot,
        ];
        #[cfg(all(
            feature = "darwin_startup_test",
            not(feature = "darwin_discovery_test")
        ))]
        let slots = [dynamic::library_got, dynamic::rebase_slot];
        #[cfg(feature = "darwin_startup_test")]
        for (address, target) in slots
            .into_iter()
            .zip([state.startup.ny_target, state.startup.rebase_target])
        {
            let mut word = [0; 8];
            state
                .execution
                .copy_from_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    client,
                    address,
                    &mut word,
                )
                .unwrap_or_else(|_| fail("startup_table_copy"));
            if u64::from_le_bytes(word) != target {
                fail("startup_table_changed");
            }
        }
    }
    #[cfg(feature = "darwin_discovery_test")]
    let (write_bytes, exiting) = (
        |site| state.discovered.write_bytes(value, site, state.committed),
        state.discovered.matches_exit(value),
    );
    #[cfg(not(feature = "darwin_discovery_test"))]
    let (write_bytes, exiting) = (
        |site| fixture::matches_write(value, site).then_some(fixture::message.as_slice()),
        fixture::matches_exit(value),
    );
    let index = state.calls;
    if index > state.reply_limit() || (index > 0 && state.replies[index - 1].is_none()) {
        fail("call_sequence");
    }
    if exiting {
        if !state.ready_to_exit(index) {
            fail("incomplete_output");
        }
    } else if index == state.reply_limit() {
        fail("write_limit");
    } else if index < state.first_write() {
        // Never copy from the caller on the invalid descriptor path.
        if write_bytes(write_site::invalid_descriptor).is_none() {
            fail("trap_shape");
        }
    } else {
        let message =
            write_bytes(write_site::standard_output).unwrap_or_else(|| fail("trap_shape"));
        let bytes = state
            .output
            .get_mut(state.committed..)
            .and_then(|tail| tail.get_mut(..message.len()))
            .unwrap_or_else(|| fail("message_length"));
        state
            .execution
            .copy_from_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                client,
                value.source_index,
                bytes,
            )
            .unwrap_or_else(|_| fail("message_copy"));
        if bytes != message {
            fail("message_content");
        }
        state.staged = Some(bytes.len());
    }
    let expected_context = if state.calls == 0 {
        scheduler_context::initial
    } else {
        scheduler_context::saved
    };
    #[cfg(feature = "darwin_discovery_test")]
    {
        // Check the live errno, guard, marker and saved PCs without
        // assuming a particular C prologue or local frame size.
        let mut bytes = [0; 16];
        let mut saved = [0; 8];
        let mut shim = [0; 8];
        for (address, out) in [
            (darwin_stack_top - 16, bytes.as_mut_slice()),
            (value.stack_pointer, saved.as_mut_slice()),
            (darwin_stack_top - 40, shim.as_mut_slice()),
        ] {
            state
                .execution
                .copy_from_user(
                    &state.tasks,
                    &state.circles,
                    &state.scheduler,
                    client,
                    address,
                    out,
                )
                .unwrap_or_else(|_| fail("runtime_stack_copy"));
        }
        let words = core::array::from_fn(|i| {
            u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap())
        });
        let shim_slot = u64::from_le_bytes(shim);
        let stack_ok = match state.discovered.main_return {
            Some(exit_pc) => discovery::main_stack_matches(
                exiting,
                value.stack_pointer,
                words,
                shim_slot,
                exit_pc,
            ),
            None => discovery::stack_matches(state.calls, value.stack_pointer, words),
        };
        if !stack_ok
            || !state
                .discovered
                .observes_call(exiting, u64::from_le_bytes(saved))
        {
            fail("runtime_stack_shape");
        }
        state.observations[state.calls] = Some(observation {
            errno: words[0] as u32,
            marker: words[1],
            shim_slot,
        });
    }
    #[cfg(all(
        feature = "darwin_runtime_test",
        not(feature = "darwin_discovery_test")
    ))]
    {
        // Read the live caller's frame only after checking the trap and RSP,
        // before scheduling the veil. No guest address is dereferenced here.
        let mut bytes = [0; library::frame_bytes];
        state
            .execution
            .copy_from_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                client,
                value.stack_pointer,
                &mut bytes,
            )
            .unwrap_or_else(|_| fail("runtime_stack_copy"));
        let observed = library::observe(state.calls, &bytes, &value)
            .unwrap_or_else(|| fail("runtime_stack_shape"));
        state.observations[state.calls] = Some(observed);
    }
    state.traps[state.calls] = value;
    state.calls += 1;
    let handoff = state
        .scheduler
        .prepare_call_handoff(
            &mut state.tasks,
            client,
            service,
            &mut state.waiting,
            &mut state.pending,
        )
        .unwrap_or_else(|_| fail("call_handoff"))
        .commit();
    if handoff.task() != service || handoff.context() != expected_context {
        fail("veil_dispatch");
    }
    let selected = state.select(veil);
    state.suspended();
    resume(state, selected)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn x86_64_native_application_gate_dispatch(
    frame: *mut scheduler_frame,
) -> *mut scheduler_frame {
    let (state, value) = capture(frame);
    let [client, service] = state.identities;
    if state.selected != veil
        || value.vector != gate_vector
        || !(1..=3).contains(&value.accumulator)
        || state.sites[value.accumulator as usize - 1] != value.instruction_pointer
    {
        fail("native_gate");
    }
    let (blocked, sequence) = state.suspended();
    let request = state.traps[state.calls - 1];
    if value.accumulator == 1 {
        let bytes = fixture::record(request);
        let destination = value.destination_index;
        if state.delivered
            || value.source_index != bytes.len() as u64
            || !(user_data_base + 4096..=user_data_base + 8192 - bytes.len() as u64)
                .contains(&destination)
        {
            fail("veil_request");
        }
        state
            .execution
            .copy_to_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                service,
                destination,
                &bytes,
            )
            .unwrap_or_else(|_| fail("veil_delivery"));
        state.delivered = true;
        // SAFETY: Only the authenticated veil frame is writable here. Return
        // the byte count and opaque request sequence to its native binding.
        unsafe {
            (*frame).accumulator = bytes.len() as u64;
            (*frame).register_10 = sequence;
        }
        return resume(state, frame);
    }
    if !state.delivered || value.register_10 != sequence {
        fail("reply_sequence");
    }
    let result = value.destination_index;
    let secondary = value.source_index;
    let carry = value.data;
    let first_write = state.first_write();
    let terminal = match (state.calls, value.accumulator) {
        (1, 2)
            if first_write == 1
                && state.staged.is_none()
                && write_site::invalid_descriptor.matches_reply(
                    request.data,
                    result,
                    secondary,
                    carry,
                ) =>
        {
            false
        }
        (n, 2)
            if n > first_write
                && n <= state.reply_limit()
                && state.staged == Some(request.data as usize)
                && write_site::standard_output.matches_reply(
                    request.data,
                    result,
                    secondary,
                    carry,
                ) =>
        {
            false
        }
        (n, 3)
            if state.staged.is_none()
                && state.ready_to_exit(n - 1)
                && result == request.destination_index
                && result == 0 =>
        {
            true
        }
        _ => fail("veil_result"),
    };
    let transition = state
        .scheduler
        .prepare_call_reply(&mut state.tasks, &mut state.pending, &mut state.waiting)
        .unwrap_or_else(|_| fail("reply_authority"))
        .commit();
    if transition.task() != client || transition.context() != scheduler_context::saved {
        fail("reply_task");
    }
    state.delivered = false;
    if terminal {
        // Consume the sealed handoff, then retire both contexts in this same
        // excluded interval. No result is written and no exit frame resumes.
        state
            .scheduler
            .retire_waiting_veil(&mut state.tasks, &mut state.waiting)
            .unwrap_or_else(|_| fail("retire_veil"));
        state
            .scheduler
            .complete_current(&mut state.tasks, client)
            .unwrap_or_else(|_| fail("retire_caller"));
        state.status = Some(result);
        state.finish();
    }
    let expected = fixture::returned_frame(request, result, secondary, carry)
        .unwrap_or_else(|| fail("reply_shape"));
    // SAFETY: The scheduler has consumed this exact call's authority. Both
    // frames remain in private retained stacks with IRQ/NMI excluded. Read
    // all 22 words back independently before allowing the caller to resume.
    let observed = unsafe {
        (*blocked).accumulator = result;
        // The error gate has no second result. Keep the caller's original
        // RDX so the retry can reuse its count without reloading it.
        if carry == 0 {
            (*blocked).data = secondary;
        }
        (*blocked).flags = ((*blocked).flags & !1) | carry;
        (*frame).accumulator = 1;
        ptr::read_volatile(blocked)
    };
    if observed != expected {
        fail("reply_frame_effect");
    }
    let accepted = state.staged.take().unwrap_or(0);
    // The copy above was bounded by the unused tail of the capture.
    state.committed += accepted;
    state.replies[state.calls - 1] = Some(write_completion {
        frame: observed,
        accepted,
    });
    let selected = state.select(caller);
    resume(state, selected)
}

pub(super) fn user_frame_valid(frame: *const interrupts::interrupt_frame) -> bool {
    let pointer = active.load(Ordering::Acquire);
    // SAFETY: Serial interrupt entry precedes any handler borrow.
    !pointer.is_null() && unsafe { (&*pointer).frame_valid(frame.cast()) }
}

pub(super) fn timer(
    frame: *mut interrupts::interrupt_frame,
    observed: monotonic_instant,
) -> Option<*mut interrupts::interrupt_frame> {
    let (state, _) = capture(frame.cast());
    if observed.timebase().slot() != 0
        || observed.timebase().generation() != crate::time::boot_timebase_generation
        || observed.tick() <= state.last_tick
        || observed.tick() > 10_000
    {
        fail("timer");
    }
    state.last_tick = observed.tick();
    Some(resume(state, frame.cast()).cast())
}

pub(super) fn fault(
    _: *mut exceptions::exception_frame,
    snapshot: exceptions::exception_snapshot,
) -> Option<*mut exceptions::exception_frame> {
    let _ = writeln!(
        serial_port::com1(),
        r#"{{"schema":1,"event":"kernel.darwin_application_test.fault","level":"fatal","vector":{},"error":{},"rip":"{:#x}","rsp":"{:#x}"}}"#,
        snapshot.vector,
        snapshot.error_code,
        snapshot.instruction_pointer,
        snapshot.stack_pointer
    );
    if super::application_fault::classify_user_fault(snapshot) {
        fail("unexpected_user_fault")
    }
    fail("unexpected_machine_fault")
}

pub(super) fn resume_kernel_after_fault() -> ! {
    fail("unexpected_fault_resume")
}

// Construct each owner in its final supervisor BSS location. No allocator
// borrow or mutable runtime reference crosses the transfer to userspace.
#[inline(never)]
fn initialize() -> (*mut runtime, crate::memory::physical::frame_accounting) {
    let (image, native, sites) = payloads();
    #[cfg(not(feature = "darwin_dynamic_test"))]
    let entry = checked(fixture::admit_fixture(image));
    #[cfg(all(
        feature = "darwin_dynamic_test",
        not(feature = "darwin_discovery_test")
    ))]
    // SAFETY: The linker wrapper contributes this exact, immutable array.
    // The host compares the whole read-only symbol with the input dylib.
    let link = checked(dynamic::admit(
        image,
        unsafe { &anomalous_darwin_library },
        #[cfg(feature = "darwin_startup_test")]
        // SAFETY: The same retained read-only symbol contract covers reply.
        unsafe {
            &anomalous_darwin_reply
        },
    ));
    #[cfg(all(
        feature = "darwin_dynamic_test",
        not(feature = "darwin_discovery_test")
    ))]
    let (image, entry) = (&image[..paging::page_size as usize], fixture::entry_rip);
    let pointer = storage.0.get().cast::<runtime>();
    memory::with_frame_allocator(|allocator| {
        let initial = allocator.accounting();
        #[cfg(feature = "darwin_discovery_test")]
        // SAFETY: The linker symbols are complete read-only libraries whose
        // content the image builder compared with the original inputs.
        let link = checked(unsafe {
            discovery::admit(
                image,
                &anomalous_darwin_library,
                &anomalous_darwin_reply,
                initial.free,
            )
        });
        #[cfg(feature = "darwin_discovery_test")]
        let process = checked(discovery::process::read(
            &mut super::fw_cfg::hardware_ports,
            link.selected.main_return.is_some(),
        ));
        #[cfg(feature = "darwin_discovery_test")]
        let (image, entry) = (
            &image[..paging::page_size as usize],
            link.selected.plan.entry,
        );
        // SAFETY: The boot latch owns uninitialized BSS exclusively. Do not
        // form a whole-runtime reference before both identities are written.
        let state = unsafe {
            #[cfg(not(feature = "darwin_dynamic_test"))]
            ptr::addr_of_mut!((*pointer).circles).write(circle_table::new());
            #[cfg(feature = "darwin_dynamic_test")]
            {
                ptr::addr_of_mut!((*pointer).circles).write(circle_table::new_darwin_dynamic());
                ptr::addr_of_mut!((*pointer).targets).write(link.targets);
                #[cfg(feature = "darwin_startup_test")]
                ptr::addr_of_mut!((*pointer).startup).write(link.startup);
                #[cfg(feature = "darwin_discovery_test")]
                ptr::addr_of_mut!((*pointer).discovered).write(link.selected);
            }
            ptr::addr_of_mut!((*pointer).tasks).write(task_table::new());
            ptr::addr_of_mut!((*pointer).scheduler)
                .write(scheduler_table::new(2).unwrap_or_else(|_| fail("scheduler")));
            ptr::addr_of_mut!((*pointer).execution).write(owned_execution::new());
            ptr::addr_of_mut!((*pointer).cpu).write(cpu_session::new());
            ptr::addr_of_mut!((*pointer).selected).write(caller);
            ptr::addr_of_mut!((*pointer).pending).write(None);
            ptr::addr_of_mut!((*pointer).waiting).write(None);
            ptr::addr_of_mut!((*pointer).sites).write(sites);
            ptr::addr_of_mut!((*pointer).delivered).write(false);
            ptr::addr_of_mut!((*pointer).calls).write(0);
            #[cfg(feature = "darwin_runtime_test")]
            ptr::addr_of_mut!((*pointer).observations).write([None; trap_capacity]);
            ptr::addr_of_mut!((*pointer).traps).write([scheduler_frame::initial(0); trap_capacity]);
            ptr::addr_of_mut!((*pointer).committed).write(0);
            ptr::addr_of_mut!((*pointer).output).write([0; fixture::output_capacity]);
            ptr::addr_of_mut!((*pointer).staged).write(None);
            ptr::addr_of_mut!((*pointer).replies).write([None; reply_capacity]);
            ptr::addr_of_mut!((*pointer).status).write(None);
            ptr::addr_of_mut!((*pointer).last_tick).write(0);
            ptr::addr_of_mut!((*pointer).kernel_cr3).write(paging::read_cr3());
            ptr::addr_of_mut!((*pointer).bootstrap_stack)
                .write(descriptors::selected_privilege_stack_top());
            ptr::addr_of_mut!((*pointer).kernel_stack).write(0);
            let execution = &mut *ptr::addr_of_mut!((*pointer).execution);
            let circles = &mut *ptr::addr_of_mut!((*pointer).circles);
            let tasks = &mut *ptr::addr_of_mut!((*pointer).tasks);
            checked(execution.prepare_darwin(
                allocator,
                circles,
                image,
                entry,
                native,
                #[cfg(feature = "darwin_dynamic_test")]
                &link,
            ));
            // Neither the stack nor the sealed GOT is native writable data.
            if execution.read_data(caller, 0).is_some()
                || execution.write_data(caller, 0, 1) != Err("owned_data_extent")
                || execution.read_stack(caller, 0) != Some(0)
                || execution.read_stack(veil, 0) != Some(0)
                || execution.read_data(veil, 0) != Some(0)
            {
                fail("initial_storage");
            }
            #[cfg(feature = "darwin_discovery_test")]
            {
                if let Some(input) = &process {
                    for (offset, word) in input.words() {
                        checked(execution.write_stack(caller, offset, word));
                    }
                    if input
                        .words()
                        .any(|(offset, word)| execution.read_stack(caller, offset) != Some(word))
                    {
                        fail("darwin_process_copy");
                    }
                }
                ptr::addr_of_mut!((*pointer).process).write(process.map(|input| input.receipt));
            }
            let identities = core::array::from_fn(|index| {
                checked(execution.commit(index, tasks, circles, 601 + index as u64))
            });
            ptr::addr_of_mut!((*pointer).identities).write(identities);
            &mut *pointer
        };
        for (index, id) in state.identities.into_iter().enumerate() {
            state
                .scheduler
                .admit(&mut state.circles, &mut state.tasks, id)
                .unwrap_or_else(|_| fail("task_admission"));
            let bounds = checked(state.execution.admission(index)).bounds();
            let frame = checked(state.execution.frame(index));
            let mut initial_frame = scheduler_frame::initial(bounds.entry());
            initial_frame.stack_pointer = bounds.initial_stack_pointer();
            // SAFETY: The two retained supervisor frames came from
            // prepare_darwin. Neither task has run. Admit the timer for both.
            if !state.execution.frame_owned(index, frame)
                || unsafe { ptr::read(frame) } != initial_frame
            {
                fail("initial_frame");
            }
            unsafe {
                #[cfg(feature = "darwin_startup_test")]
                if index == caller {
                    // Give the unpublished client its two checked user PCs.
                    // Only its CPL3 entry shim calls these functions.
                    [(*frame).register_12, (*frame).register_13] = state.startup.initializers;
                    // The pinned initializers and shim preserve these three
                    // registers until the call to main. Never seed the veil.
                    #[cfg(feature = "darwin_discovery_test")]
                    if let Some(input) = state.process {
                        [
                            (*frame).destination_index,
                            (*frame).source_index,
                            (*frame).data,
                        ] = input.registers();
                    }
                }
                (*frame).flags |= 0x200;
            }
        }
        // SAFETY: All mappings, stacks and aliases remain retained until finish.
        checked(unsafe { state.execution.activate(allocator) });
        let live = allocator.accounting();
        // Each additional file page adds one data frame and one lease.
        // All share the client PT. The veil and transition stacks stay fixed.
        let extra = usize::from(super::darwin_mapping::region_count) - 2;
        if live.free.checked_add(41 + extra) != Some(initial.free)
            || live.data_owned != 23 + extra
            || live.table_owned != 18
            || live.active_leases != 9 + extra
            || live.bound_leases != 9 + extra
            || checked(state.execution.root(caller)) == checked(state.execution.root(veil))
            || checked(state.execution.transition_stack_top(caller))
                == checked(state.execution.transition_stack_top(veil))
        {
            fail("live_ownership");
        }
        (pointer, initial)
    })
    .unwrap_or_else(|e| fail(e.reason()))
}

pub(super) fn run() -> ! {
    if started.swap(true, Ordering::AcqRel)
        || is_active()
        || !interrupts::restrict_to_scheduler_timer()
        || !tls_bases_are_zero()
    {
        fail("initial_state");
    }
    // SAFETY: The console aperture is valid only under the bootstrap root.
    let _aperture = unsafe { crate::console::withdraw_interrupt_failure_surface() }
        .unwrap_or_else(|| fail("framebuffer"));
    let (pointer, initial) = initialize();
    #[cfg(feature = "darwin_discovery_test")]
    // SAFETY: initialized the sole retained owner above. Copy the plan
    // before the first mutable borrow or task publication.
    let selected = unsafe { (*pointer).discovered };
    #[cfg(feature = "darwin_discovery_test")]
    let (entry, length) = (selected.plan.entry, selected.client.len());
    #[cfg(not(feature = "darwin_discovery_test"))]
    let (entry, length) = (fixture::entry_rip, fixture::fixture_size);
    let _ = writeln!(
        serial_port::com1(),
        r#"{{"schema":1,"event":"kernel.darwin_application_test.ready","level":"info","entry":"{:#x}","stack":"{darwin_stack_top:#x}","image_bytes":{},"reserved_bytes":{}}}"#,
        entry,
        length,
        fixture::pagezero_limit
    );
    let frame = {
        // SAFETY: Sole unpublished, initialized owner. Its address stays fixed.
        let state = unsafe { &mut *pointer };
        #[cfg(feature = "darwin_discovery_test")]
        {
            let mut port = serial_port::com1();
            let [app, calls, reply] = selected.plan.images;
            let imports = selected.plan.client();
            let _ = write!(
                port,
                r#"{{"schema":1,"event":"kernel.darwin_application_test.discovered","level":"info","seed":{},"client_base":"{:#x}","library_base":"{:#x}","reply_base":"{:#x}","direct":{},"imports":{},"sha256":""#,
                selected.seed,
                app.base,
                calls.base,
                reply.base,
                selected.plan.direct_count,
                imports.len()
            );
            for byte in selected.digest {
                let _ = write!(port, "{byte:02x}");
            }
            let _ = writeln!(port, "\"}}");
            let _ = write!(
                port,
                r#"{{"schema":1,"event":"kernel.darwin_application_test.bound","level":"info","library_base":"{:#x}","library_bytes":{},"got":"{:#x}""#,
                calls.base,
                dynamic::library_size,
                imports[0].slot
            );
            for b in imports {
                use anomalous_macho_adapter::darwin_link::symbol;
                let label = match b.symbol {
                    symbol::exit => "__exit",
                    symbol::error => "___error",
                    symbol::write => "_write",
                };
                let _ = write!(port, r#","{label}":"{:#x}""#, b.target);
            }
            let _ = writeln!(port, "}}");
        }
        #[cfg(all(
            feature = "darwin_dynamic_test",
            not(feature = "darwin_discovery_test")
        ))]
        {
            let [exit, error, write] = state.targets;
            let _ = writeln!(
                serial_port::com1(),
                r#"{{"schema":1,"event":"kernel.darwin_application_test.bound","level":"info","library_base":"{:#x}","library_bytes":{},"got":"{:#x}","__exit":"{exit:#x}","___error":"{error:#x}","_write":"{write:#x}"}}"#,
                dynamic::library_base,
                dynamic::library_size,
                dynamic::got
            );
        }
        checked(unsafe { state.cpu.prepare_linux() });
        let first = state
            .scheduler
            .start_next(&mut state.tasks)
            .unwrap_or_else(|_| fail("start"));
        if first.task() != state.identities[caller] || first.context() != scheduler_context::initial
        {
            fail("first_task");
        }
        state.select(caller)
    };
    active.store(pointer, Ordering::Release);
    // SAFETY: The validated frame, saved kernel RSP cell and CPU owner stay
    // resident until the nonlocal terminal return.
    let status = unsafe {
        if !(*pointer).cpu.restore_task(caller) {
            fail("initial_cpu");
        }
        x86_64_application_enter(frame, ptr::addr_of_mut!((*pointer).kernel_stack))
    };
    if status != completion_status
        || is_active()
        || dispatch_active.load(Ordering::Acquire)
        || interrupts::interrupts_enabled()
        || !tls_bases_are_zero()
    {
        fail("continuation");
    }
    // SAFETY: All handler access was withdrawn on terminal return.
    let state = unsafe { &mut *pointer };
    if paging::read_cr3() != state.kernel_cr3
        || !state.cpu.storage_is_cleared()
        || !state.cpu.linux_entry_is_restored()
        || state.calls == 0
        || !state.ready_to_exit(state.calls - 1)
        || state.status != Some(0)
        || state.staged.is_some()
        || state
            .replies
            .iter()
            .enumerate()
            .any(|(i, reply)| reply.is_some() != (i < state.calls - 1))
        || state.waiting.is_some()
        || state.pending.is_some()
        || state.delivered
    {
        fail("terminal_state");
    }
    for id in state.identities {
        if !state
            .tasks
            .snapshot(id)
            .is_ok_and(|t| t.state() == task_state::exited)
            || state
                .scheduler
                .withdraw_terminal_context(&mut state.circles, &mut state.tasks, id)
                != Ok(scheduler_context::saved)
        {
            fail("withdraw");
        }
    }
    memory::with_frame_allocator(|allocator| {
        // SAFETY: Bootstrap root/stack restored, no consumer can select either task.
        checked(unsafe {
            state
                .execution
                .finish(allocator, &mut state.tasks, &mut state.circles)
        });
        if allocator.accounting() != initial
            || state.circles.accounting() != circle_table::new().accounting()
            || state.tasks.active_count() != 0
            || state.tasks.attached_context_count() != 0
            || !state
                .scheduler
                .snapshot(&state.tasks)
                .is_ok_and(|s| s.admitted() == 0 && s.runnable() == 0 && s.current().is_none())
        {
            fail("final_accounting");
        }
    })
    .unwrap_or_else(|e| fail(e.reason()));
    interrupts::disable_external_interrupts();
    if !interrupts::scheduler_interrupts_are_masked() {
        fail("final_interrupts");
    }
    report(state);
    super::qemu_exit_success();
    super::halt_forever()
}

fn report(state: &runtime) {
    let first_write = state.first_write();
    let exit_index = state.calls - 1;
    let exit = state.traps[exit_index];
    let status = state.status.unwrap_or_else(|| fail("missing_exit"));
    let mut port = serial_port::com1();
    #[cfg(feature = "darwin_startup_test")]
    {
        let marker = state.observations[0]
            .unwrap_or_else(|| fail("startup_observation"))
            .marker;
        let [first_init, second_init] = state.startup.initializers;
        #[cfg(feature = "darwin_discovery_test")]
        let (reply_base, rebase_slot) = (
            state.discovered.plan.images[2].base,
            state.discovered.plan.rebase.slot,
        );
        #[cfg(not(feature = "darwin_discovery_test"))]
        let (reply_base, rebase_slot) = (dynamic::reply_base, dynamic::rebase_slot);
        let _ = writeln!(
            port,
            r#"{{"schema":1,"event":"kernel.darwin_application_test.initialized","level":"info","reply_base":"{:#x}","reply_bytes":{},"ny_target":"{:#x}","rebase_slot":"{:#x}","rebase_target":"{:#x}","first_init":"{first_init:#x}","second_init":"{second_init:#x}","marker":"{marker:#x}"}}"#,
            reply_base,
            dynamic::reply_size,
            state.startup.ny_target,
            rebase_slot,
            state.startup.rebase_target
        );
    }
    #[cfg(feature = "darwin_discovery_test")]
    if let Some(input) = state.process {
        let _ = write!(
            port,
            r#"{{"schema":1,"event":"kernel.darwin_application_test.process","level":"info","argc":{},"envc":{},"bytes":{},"sha256":""#,
            input.argc, input.envc, input.bytes
        );
        for byte in input.digest {
            let _ = write!(port, "{byte:02x}");
        }
        let _ = writeln!(port, "\"}}");
    }
    if first_write == 1 {
        let first = state.traps[0];
        let refused = state.replies[0].unwrap_or_else(|| fail("missing_refusal"));
        let _ = writeln!(
            port,
            r#"{{"schema":1,"event":"kernel.darwin_application_test.refused","level":"info","selector":"{:#x}","fd":{},"buffer":"{:#x}","count":{},"return_rip":"{:#x}","value":{},"rdx":{},"carry":{},"bytes_accepted":{}}}"#,
            first.accumulator,
            first.destination_index,
            first.source_index,
            first.data,
            first.instruction_pointer,
            refused.frame.accumulator,
            refused.frame.data,
            refused.frame.flags & 1,
            refused.accepted
        );
    }
    let mut remaining = &state.output[..state.committed];
    for index in first_write..exit_index {
        let write = state.traps[index];
        let written = state.replies[index].unwrap_or_else(|| fail("missing_reply"));
        let (stdout, rest) = remaining
            .split_at_checked(written.accepted)
            .filter(|(s, _)| !s.is_empty() && s.len() as u64 == write.data)
            .unwrap_or_else(|| fail("missing_stdout"));
        remaining = rest;
        let reply = written.frame;
        let _ = writeln!(
            port,
            r#"{{"schema":1,"event":"kernel.darwin_application_test.held","level":"info","selector":"{:#x}","fd":{},"buffer":"{:#x}","count":{},"return_rip":"{:#x}","user":{},"bytes_verified":{},"blocked":1}}"#,
            write.accumulator,
            write.destination_index,
            write.source_index,
            write.data,
            write.instruction_pointer,
            u8::from(write.code_segment & 3 == 3),
            stdout.len()
        );
        let _ = write!(
            port,
            r#"{{"schema":1,"event":"kernel.darwin_application_test.write","level":"info","value":{},"secondary":{},"carry":{},"stdout_hex":""#,
            reply.accumulator,
            reply.data,
            reply.flags & 1
        );
        for byte in stdout {
            let _ = write!(port, "{byte:02x}");
        }
        let _ = writeln!(port, "\"}}");
    }
    if !remaining.is_empty() {
        fail("unreported_stdout");
    }
    #[cfg(feature = "darwin_discovery_test")]
    if first_write == 0 {
        let (Some(in_main), Some(at_exit)) =
            (state.observations[0], state.observations[exit_index])
        else {
            fail("main_observations");
        };
        let _ = writeln!(
            port,
            r#"{{"schema":1,"event":"kernel.darwin_application_test.returned","level":"info","main_return":"{:#x}","exit_return":"{:#x}","status":{status}}}"#,
            in_main.shim_slot, at_exit.shim_slot
        );
    }
    let _ = writeln!(
        port,
        r#"{{"schema":1,"event":"kernel.darwin_application_test.exit","level":"info","selector":"{:#x}","status":{status},"return_rip":"{:#x}"}}"#,
        exit.accumulator, exit.instruction_pointer
    );
    #[cfg(feature = "darwin_discovery_test")]
    {
        if first_write == 0 {
            let (Some(before), Some(success)) =
                (state.observations[0], state.observations[exit_index])
            else {
                fail("main_observations");
            };
            let _ = writeln!(
                port,
                r#"{{"schema":1,"event":"kernel.darwin_application_test.runtime","level":"info","errno_address":"{:#x}","errno_before":{},"errno_after_success":{},"caller":"c11-main"}}"#,
                darwin_stack_top - 16,
                before.errno,
                success.errno
            );
        } else {
            let [Some(before), Some(error), Some(success), ..] = state.observations else {
                fail("runtime_observations");
            };
            let _ = writeln!(
                port,
                r#"{{"schema":1,"event":"kernel.darwin_application_test.runtime","level":"info","errno_address":"{:#x}","errno_before":{},"errno_after_error":{},"errno_after_success":{},"caller":"c11-discovery"}}"#,
                darwin_stack_top - 16,
                before.errno,
                error.errno,
                success.errno
            );
        }
    }
    #[cfg(all(
        feature = "darwin_runtime_test",
        not(feature = "darwin_discovery_test")
    ))]
    {
        let caller_field = if cfg!(feature = "darwin_startup_test") {
            r#","caller":"c11-startup""#
        } else if cfg!(feature = "darwin_dynamic_test") {
            r#","caller":"c11-dynamic""#
        } else if cfg!(feature = "darwin_c_test") {
            r#","caller":"c11""#
        } else {
            ""
        };
        let [Some(before), Some(error), Some(success)] = state.observations else {
            fail("runtime_observations");
        };
        let _ = writeln!(
            port,
            r#"{{"schema":1,"event":"kernel.darwin_application_test.runtime","level":"info","errno_address":"{:#x}","errno_before":{},"errno_after_error":{},"errno_after_success":{},"failure_result":"{:#x}","success_result":{}{caller_field}}}"#,
            before.address, before.errno, error.errno, success.errno, error.result, success.result
        );
    }
    let _ = writeln!(
        port,
        r#"{{"schema":1,"event":"kernel.darwin_application_test.passed","level":"info","traps":{},"replies":{},"exits":1,"resources_restored":1}}"#,
        state.calls,
        state.replies.iter().flatten().count()
    );
}
