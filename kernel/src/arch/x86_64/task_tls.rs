#![cfg_attr(not(test), allow(dead_code))]

//! Native FS-base ownership. Linux TLS layout and syscall policy are separate.
//! The sole BSP excludes IRQ/NMI while manipulating this non-copyable owner.
//! Assembly captures before selector loads, clears all bases before Rust, and
//! restores a staged base only after the final user-selector loads.

use crate::identity::task_identity;
use core::{
    arch::asm,
    ptr,
    sync::atomic::{AtomicBool, Ordering},
};

const fs_msr: u32 = 0xc000_0100;
const gs_msr: u32 = 0xc000_0101;
const kernel_gs_msr: u32 = 0xc000_0102;
const fsgsbase: u64 = 1 << 16;
const kernel_selector: u16 = 0x10;
const user_limit: u64 = 0x0000_8000_0000_0000;
const inactive: u64 = 0;
const clean_kernel: u64 = 1;
const staged: u64 = 2;
const user_active: u64 = 3;
const captured: u64 = 4;
const failed: u64 = 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum tls_error {
    state,
    identity,
    controls,
    frame,
    observation,
    base,
    restore,
}
impl tls_error {
    pub(super) const fn reason(self) -> &'static str {
        match self {
            Self::state => "task_tls_state",
            Self::identity => "task_tls_identity",
            Self::controls => "task_tls_controls",
            Self::frame => "task_tls_frame",
            Self::observation => "task_tls_observation",
            Self::base => "task_tls_base",
            Self::restore => "task_tls_restore",
        }
    }
}

// All words are inert observations or a single scoped assembly handoff. No
// caller can construct task authority from a copied capsule. Offsets are passed
// to assembly below rather than duplicated as unexplained literals.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct capsule {
    phase: u64,
    frame: u64,
    slot: u64,
    return_fs: u64,
    fs_selector: u64,
    fs: u64,
    gs_selector: u64,
    gs: u64,
    kernel_gs: u64,
}
impl capsule {
    const fn zero() -> Self {
        Self {
            phase: inactive,
            frame: 0,
            slot: 0,
            return_fs: 0,
            fs_selector: 0,
            fs: 0,
            gs_selector: 0,
            gs: 0,
            kernel_gs: 0,
        }
    }
    const fn clean() -> Self {
        Self {
            phase: clean_kernel,
            ..Self::zero()
        }
    }
}
const _: () = assert!(core::mem::size_of::<capsule>() == 72);

static owner_taken: AtomicBool = AtomicBool::new(false);
// SAFETY: Sole BSP with IRQ/NMI excluded. The session acquires the singleton
// before publishing phase1; only the inspected assembly and that session write
// it. The entry/return capsule is never a userspace mapping or escaped slice.
#[unsafe(no_mangle)]
static mut x86_64_task_tls_capsule: capsule = capsule::zero();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct controls {
    cr4: u64,
    flags: u64,
    fs_selector: u16,
    gs_selector: u16,
    fs: u64,
    gs: u64,
    kernel_gs: u64,
}
impl controls {
    fn clean(self) -> bool {
        self.cr4 & fsgsbase == 0
            && self.flags & (1 << 9) == 0
            && self.fs_selector == kernel_selector
            && self.gs_selector == kernel_selector
            && self.fs == 0
            && self.gs == 0
            && self.kernel_gs == 0
    }
}

// Padding-free words make retirement and final storage wiping literal, rather
// than only assigning an Option discriminant. Identity components remain
// private comparison metadata; they never construct or grant task authority.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct task_state {
    task_slot: u64,
    task_generation: u64,
    circle_slot: u64,
    circle_generation: u64,
    fs: u64,
}
impl task_state {
    const fn empty() -> Self {
        Self {
            task_slot: 0,
            task_generation: 0,
            circle_slot: 0,
            circle_generation: 0,
            fs: 0,
        }
    }
    fn bound(identity: task_identity) -> Self {
        Self {
            task_slot: identity.task().slot() as u64,
            task_generation: identity.task().generation_value(),
            circle_slot: identity.circle().slot() as u64,
            circle_generation: identity.circle().generation_value(),
            fs: 0,
        }
    }
    fn matches(&self, identity: task_identity) -> bool {
        self.task_slot == identity.task().slot() as u64
            && self.task_generation == identity.task().generation_value()
            && self.circle_slot == identity.circle().slot() as u64
            && self.circle_generation == identity.circle().generation_value()
    }
}
const _: () = assert!(core::mem::size_of::<task_state>() == 5 * 8);

// Pure state transitions are exercised without executing privileged operations.
#[repr(C)]
#[derive(Debug, Eq, PartialEq)]
struct state {
    tasks: [task_state; 2],
    // Zero means none/inactive; live indices are stored as one or two.
    current: u64,
    active: u64,
}
impl state {
    const fn new() -> Self {
        Self {
            tasks: [task_state::empty(); 2],
            current: 0,
            active: 0,
        }
    }
    fn prepare(
        &mut self,
        identities: [task_identity; 2],
        hardware: controls,
    ) -> Result<(), tls_error> {
        if self.active != 0 || self.tasks != [task_state::empty(); 2] || self.current != 0 {
            return Err(tls_error::state);
        }
        if identities[0] == identities[1] {
            return Err(tls_error::identity);
        }
        if !hardware.clean() {
            return Err(tls_error::controls);
        }
        self.tasks = identities.map(task_state::bound);
        self.active = 1;
        Ok(())
    }
    fn index(&self, identity: task_identity) -> Result<usize, tls_error> {
        if self.active != 1 {
            return Err(tls_error::state);
        }
        self.tasks
            .iter()
            .position(|task| task.matches(identity))
            .ok_or(tls_error::identity)
    }
    fn check(&self, entry: &capsule, hardware: controls, phase: u64) -> Result<(), tls_error> {
        if self.active != 1 || entry.phase != phase {
            return Err(tls_error::state);
        }
        if !hardware.clean() {
            return Err(tls_error::controls);
        }
        Ok(())
    }
    fn consume(
        &mut self,
        entry: &mut capsule,
        hardware: controls,
        identity: task_identity,
        frame: u64,
    ) -> Result<(), tls_error> {
        self.check(entry, hardware, captured)?;
        let index = self.index(identity)?;
        if !valid_frame(frame) || entry.frame != frame || entry.slot != index as u64 + 1 {
            return Err(tls_error::frame);
        }
        if entry.fs_selector != 0
            || entry.gs_selector != 0
            || entry.gs != 0
            || entry.kernel_gs != 0
            || entry.fs != self.tasks[index].fs
            || entry.return_fs != self.tasks[index].fs
        {
            return Err(tls_error::observation);
        }
        *entry = capsule::clean();
        self.current = index as u64 + 1;
        Ok(())
    }
    fn stage(
        &mut self,
        entry: &mut capsule,
        hardware: controls,
        identity: task_identity,
        frame: u64,
    ) -> Result<(), tls_error> {
        self.check(entry, hardware, clean_kernel)?;
        let index = self.index(identity)?;
        if !valid_frame(frame) {
            return Err(tls_error::frame);
        }
        if *entry != capsule::clean() {
            return Err(tls_error::state);
        }
        *entry = capsule {
            phase: staged,
            frame,
            slot: index as u64 + 1,
            return_fs: self.tasks[index].fs,
            ..capsule::zero()
        };
        self.current = 0;
        Ok(())
    }
    fn current_index(
        &self,
        entry: &capsule,
        hardware: controls,
        identity: task_identity,
    ) -> Result<usize, tls_error> {
        self.check(entry, hardware, clean_kernel)?;
        let index = self.index(identity)?;
        if self.current != index as u64 + 1 || *entry != capsule::clean() {
            return Err(tls_error::identity);
        }
        Ok(index)
    }
    fn set(
        &mut self,
        entry: &capsule,
        hardware: controls,
        identity: task_identity,
        base: u64,
    ) -> Result<(), tls_error> {
        let index = self.current_index(entry, hardware, identity)?;
        if base >= user_limit {
            return Err(tls_error::base);
        }
        self.tasks[index].fs = base;
        Ok(())
    }
    fn get(
        &self,
        entry: &capsule,
        hardware: controls,
        identity: task_identity,
    ) -> Result<u64, tls_error> {
        Ok(self.tasks[self.current_index(entry, hardware, identity)?].fs)
    }
    fn retire(
        &mut self,
        entry: &capsule,
        hardware: controls,
        identity: task_identity,
    ) -> Result<(), tls_error> {
        self.check(entry, hardware, clean_kernel)?;
        if *entry != capsule::clean() {
            return Err(tls_error::state);
        }
        let index = self.index(identity)?;
        // SAFETY: Exclusive access to this private padding-free five-word slot.
        // Volatile storage writes cannot leave an inactive identity payload.
        unsafe { ptr::write_volatile(&mut self.tasks[index], task_state::empty()) };
        if self.current == index as u64 + 1 {
            self.current = 0;
        }
        Ok(())
    }
    fn finish_ready(&self, entry: &capsule, hardware: controls) -> Result<(), tls_error> {
        self.check(entry, hardware, clean_kernel)?;
        if *entry != capsule::clean() || self.current != 0 || self.tasks != [task_state::empty(); 2]
        {
            return Err(tls_error::state);
        }
        Ok(())
    }
    fn is_cleared(&self) -> bool {
        // SAFETY: repr(C), two five-u64 records plus two u64 words; the exact
        // size assertion excludes all padding. Read only this live owner.
        let words = ptr::from_ref(self).cast::<u64>();
        (0..12).all(|index| unsafe { ptr::read_volatile(words.add(index)) } == 0)
    }
    fn clear(&mut self) {
        // SAFETY: This exact private, padding-free owner is exclusively borrowed.
        // The caller has completed the hardware readback before final release.
        unsafe { ptr::write_volatile(self, Self::new()) };
    }
}
const _: () = assert!(core::mem::size_of::<state>() == 12 * 8);

fn valid_frame(frame: u64) -> bool {
    frame >= 0xffff_8000_0000_0000 && frame.is_multiple_of(8) && frame.checked_add(22 * 8).is_some()
}

/// Caller retains this owner through all errors, assembly transitions and the
/// bootstrap continuation. Hardware ownership is never inferred from an index.
#[must_use = "retain TLS ownership until explicit finish after bootstrap resume"]
#[repr(transparent)]
pub(super) struct session {
    state: state,
}
impl session {
    pub(super) const fn new() -> Self {
        Self {
            state: state::new(),
        }
    }
    /// # Safety
    /// Exact two committed identities, sole BSP, IF clear/NMI masked. All task
    /// storage and the supervisor capsule remain resident until explicit finish.
    pub(super) unsafe fn prepare(
        &mut self,
        identities: [task_identity; 2],
    ) -> Result<(), tls_error> {
        let hardware = observe_controls();
        if read_capsule() != capsule::zero() {
            return Err(tls_error::state);
        }
        // Validate without publishing ownership or changing this session.
        let mut candidate = state::new();
        candidate.prepare(identities, hardware)?;
        if self.state != state::new() {
            return Err(tls_error::state);
        }
        owner_taken
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| tls_error::state)?;
        self.state = candidate;
        write_capsule(capsule::clean());
        Ok(())
    }
    /// # Safety
    /// Caller has authenticated the entire exact frame and current task/root/
    /// TSS/stack before this call. No other dispatch or alias mutation can occur.
    pub(super) unsafe fn consume_entry<F>(
        &mut self,
        identity: task_identity,
        frame: *const F,
    ) -> Result<(), tls_error> {
        self.require_owner()?;
        let mut entry = read_capsule();
        self.state
            .consume(&mut entry, observe_controls(), identity, frame as u64)?;
        write_capsule(entry);
        Ok(())
    }
    /// # Safety
    /// Exact live selected owner/root/TSS and complete return frame were checked.
    /// No task/CPU change may follow except the inspected final return helper.
    pub(super) unsafe fn stage_return<F>(
        &mut self,
        identity: task_identity,
        frame: *const F,
    ) -> Result<(), tls_error> {
        self.require_owner()?;
        let mut entry = read_capsule();
        self.state
            .stage(&mut entry, observe_controls(), identity, frame as u64)?;
        write_capsule(entry);
        Ok(())
    }
    pub(super) fn set_fs(&mut self, identity: task_identity, value: u64) -> Result<(), tls_error> {
        self.require_owner()?;
        self.state
            .set(&read_capsule(), observe_controls(), identity, value)
    }
    pub(super) fn get_fs(&self, identity: task_identity) -> Result<u64, tls_error> {
        self.require_owner()?;
        self.state
            .get(&read_capsule(), observe_controls(), identity)
    }
    /// Retire only after the runtime has made this exact task unresumable.
    /// Kernel-only API; an identity value does not grant callers retirement.
    pub(super) fn retire(&mut self, identity: task_identity) -> Result<(), tls_error> {
        self.require_owner()?;
        self.state
            .retire(&read_capsule(), observe_controls(), identity)
    }
    /// # Safety
    /// Both tasks are retired, bootstrap CR3/RSP/TSS restored, IF clear/NMI
    /// masked. Retain owner on any readback error; no task may ever resume.
    pub(super) unsafe fn finish(&mut self) -> Result<(), tls_error> {
        self.require_owner()?;
        self.state
            .finish_ready(&read_capsule(), observe_controls())?;
        // The admitted originals are exactly selectors10 and all-zero bases.
        // Clear the capsule before restoring those selectors/MSRs. Any failure
        // retains the session latch and prevents reuse, including after zeroing.
        write_capsule(capsule::zero());
        unsafe {
            asm!("mov fs, ax", "mov gs, ax", in("ax") kernel_selector, options(nostack, preserves_flags));
            write_msr(fs_msr, 0);
            write_msr(gs_msr, 0);
            write_msr(kernel_gs_msr, 0);
        }
        if read_capsule() != capsule::zero() || !observe_controls().clean() {
            return Err(tls_error::restore);
        }
        // Explicit volatile overwrite removes per-task identities and bases.
        self.state.clear();
        owner_taken.store(false, Ordering::Release);
        Ok(())
    }
    pub(super) fn kernel_is_clean(&self) -> bool {
        self.require_owner().is_ok()
            && observe_controls().clean()
            && read_capsule() == capsule::clean()
    }
    pub(super) fn storage_is_cleared(&self) -> bool {
        self.state.is_cleared()
            && !owner_taken.load(Ordering::Acquire)
            && read_capsule() == capsule::zero()
    }
    fn require_owner(&self) -> Result<(), tls_error> {
        if self.state.active == 1 && owner_taken.load(Ordering::Acquire) {
            Ok(())
        } else {
            Err(tls_error::state)
        }
    }
}

fn read_capsule() -> capsule {
    // SAFETY: Kernel-private BSP caller under the API exclusion contract.
    unsafe { ptr::read_volatile(ptr::addr_of!(x86_64_task_tls_capsule)) }
}
fn write_capsule(value: capsule) {
    // SAFETY: Exact singleton owner, IRQ/NMI excluded and no concurrent entry.
    unsafe { ptr::write_volatile(ptr::addr_of_mut!(x86_64_task_tls_capsule), value) };
}
fn read_msr(register: u32) -> u64 {
    let low: u32;
    let high: u32;
    unsafe {
        asm!("rdmsr", in("ecx") register, out("eax") low, out("edx") high, options(nostack, nomem, preserves_flags))
    };
    (u64::from(high) << 32) | u64::from(low)
}
unsafe fn write_msr(register: u32, value: u64) {
    unsafe {
        asm!("wrmsr", in("ecx") register, in("eax") value as u32, in("edx") (value >> 32) as u32, options(nostack, preserves_flags))
    };
}
fn observe_controls() -> controls {
    let cr4: u64;
    let flags: u64;
    let fs_selector: u16;
    let gs_selector: u16;
    unsafe {
        asm!("mov {}, cr4", out(reg) cr4, options(nostack, nomem, preserves_flags));
        asm!("pushfq", "pop {}", out(reg) flags, options(preserves_flags));
        asm!("mov {0:x}, fs", out(reg) fs_selector, options(nostack, nomem, preserves_flags));
        asm!("mov {0:x}, gs", out(reg) gs_selector, options(nostack, nomem, preserves_flags));
    }
    controls {
        cr4,
        flags,
        fs_selector,
        gs_selector,
        fs: read_msr(fs_msr),
        gs: read_msr(gs_msr),
        kernel_gs: read_msr(kernel_gs_msr),
    }
}

#[cfg(not(test))]
core::arch::global_asm!(include_str!("task_tls_entry.S"),
    capsule_phase = const core::mem::offset_of!(capsule, phase),
    capsule_frame = const core::mem::offset_of!(capsule, frame),
    capsule_slot = const core::mem::offset_of!(capsule, slot),
    capsule_return_fs = const core::mem::offset_of!(capsule, return_fs),
    capsule_fs_selector = const core::mem::offset_of!(capsule, fs_selector),
    capsule_fs = const core::mem::offset_of!(capsule, fs),
    capsule_gs_selector = const core::mem::offset_of!(capsule, gs_selector),
    capsule_gs = const core::mem::offset_of!(capsule, gs),
    capsule_kernel_gs = const core::mem::offset_of!(capsule, kernel_gs),
    phase_inactive = const inactive, phase_clean = const clean_kernel,
    phase_staged = const staged, phase_user = const user_active,
    phase_captured = const captured, phase_failed = const failed,
    options(att_syntax));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{circle_id, task_id};
    const frame_a: u64 = 0xffff_9000_0040_0f50;
    const frame_b: u64 = 0xffff_9000_0050_0f50;
    fn identity(slot: usize, generation: u64) -> task_identity {
        task_identity::new(
            task_id::try_from_parts(slot, generation).unwrap(),
            circle_id::try_from_parts(slot, generation).unwrap(),
        )
    }
    fn clean() -> controls {
        controls {
            cr4: 0,
            flags: 2,
            fs_selector: 0x10,
            gs_selector: 0x10,
            fs: 0,
            gs: 0,
            kernel_gs: 0,
        }
    }
    fn fixture() -> (state, capsule, [task_identity; 2]) {
        let ids = [identity(0, 1), identity(1, 7)];
        let mut value = state::new();
        value.prepare(ids, clean()).unwrap();
        (value, capsule::clean(), ids)
    }
    fn snapshot(value: &state) -> ([task_state; 2], u64, u64) {
        (value.tasks, value.current, value.active)
    }
    // Model the public observations made by the assembly; no fake owner or
    // reader is exposed outside this private state-machine unit test.
    fn entered(entry: &mut capsule) {
        assert_eq!(entry.phase, staged);
        entry.phase = captured;
        entry.fs = entry.return_fs;
    }
    fn consume_initial(
        value: &mut state,
        entry: &mut capsule,
        identity: task_identity,
        frame: u64,
    ) {
        value.stage(entry, clean(), identity, frame).unwrap();
        entered(entry);
        value.consume(entry, clean(), identity, frame).unwrap();
    }

    #[test]
    fn prepare_admits_only_exact_clean_bootstrap_and_distinct_owners() {
        let ids = [identity(0, 1), identity(1, 1)];
        let invalid = [
            controls {
                cr4: fsgsbase,
                ..clean()
            },
            controls {
                flags: 0x202,
                ..clean()
            },
            controls {
                fs_selector: 0,
                ..clean()
            },
            controls {
                gs_selector: 0,
                ..clean()
            },
            controls { fs: 1, ..clean() },
            controls { gs: 1, ..clean() },
            controls {
                kernel_gs: 1,
                ..clean()
            },
        ];
        for hardware in invalid {
            let mut value = state::new();
            assert_eq!(value.prepare(ids, hardware), Err(tls_error::controls));
            assert_eq!(value, state::new());
        }
        let mut value = state::new();
        assert_eq!(
            value.prepare([ids[0]; 2], clean()),
            Err(tls_error::identity)
        );
        assert_eq!(value, state::new());
        value.prepare(ids, clean()).unwrap();
        let before = snapshot(&value);
        assert_eq!(value.prepare(ids, clean()), Err(tls_error::state));
        assert_eq!(snapshot(&value), before);
        assert_eq!(core::mem::size_of::<capsule>(), 72);
        assert!(core::mem::size_of::<session>() <= 128);
    }

    #[test]
    fn exact_capture_consumes_once_and_rejects_selector_base_frame_and_owner_changes() {
        let (mut value, mut entry, ids) = fixture();
        value.stage(&mut entry, clean(), ids[0], frame_a).unwrap();
        entered(&mut entry);
        let actual = entry;
        let before = snapshot(&value);
        for changed in [
            capsule {
                phase: user_active,
                ..actual
            },
            capsule {
                phase: failed,
                ..actual
            },
            capsule {
                frame: frame_b,
                ..actual
            },
            capsule { slot: 2, ..actual },
            capsule {
                fs_selector: 0x2b,
                ..actual
            },
            capsule {
                gs_selector: 0x2b,
                ..actual
            },
            capsule {
                fs: 0x7000,
                ..actual
            },
            capsule {
                return_fs: 0x7000,
                ..actual
            },
            capsule { gs: 1, ..actual },
            capsule {
                kernel_gs: 1,
                ..actual
            },
        ] {
            let mut rejected = changed;
            assert!(
                value
                    .consume(&mut rejected, clean(), ids[0], frame_a)
                    .is_err()
            );
            assert_eq!(rejected, changed);
            assert_eq!(snapshot(&value), before);
        }
        for wrong in [
            ids[1],
            identity(0, 2),
            task_identity::new(ids[0].task(), ids[1].circle()),
        ] {
            assert!(value.consume(&mut entry, clean(), wrong, frame_a).is_err());
            assert_eq!(entry, actual);
            assert_eq!(snapshot(&value), before);
        }
        value.consume(&mut entry, clean(), ids[0], frame_a).unwrap();
        assert_eq!(entry, capsule::clean());
        assert_eq!(
            value.consume(&mut entry, clean(), ids[0], frame_a),
            Err(tls_error::state)
        );
        assert_eq!(value.get(&entry, clean(), ids[0]), Ok(0));
    }

    #[test]
    fn setter_is_current_only_and_rejects_the_entire_upper_address_half_atomically() {
        let (mut value, mut entry, ids) = fixture();
        consume_initial(&mut value, &mut entry, ids[0], frame_a);
        value.set(&entry, clean(), ids[0], 0x6003_b003).unwrap();
        let before = snapshot(&value);
        for bad in [
            user_limit,
            0x0001_0000_0000_0000,
            0xffff_8000_0000_0000,
            u64::MAX,
        ] {
            assert_eq!(
                value.set(&entry, clean(), ids[0], bad),
                Err(tls_error::base)
            );
            assert_eq!(snapshot(&value), before);
        }
        assert_eq!(
            value.set(&entry, clean(), ids[1], 0),
            Err(tls_error::identity)
        );
        assert_eq!(value.get(&entry, clean(), ids[1]), Err(tls_error::identity));
        for valid in [user_limit - 1, 0, 0x4000_7101] {
            value.set(&entry, clean(), ids[0], valid).unwrap();
            assert_eq!(value.get(&entry, clean(), ids[0]), Ok(valid));
        }
    }

    #[test]
    fn every_active_transition_rejects_dirty_kernel_controls_without_consumption() {
        let (mut value, mut entry, ids) = fixture();
        consume_initial(&mut value, &mut entry, ids[0], frame_a);
        for hardware in [
            controls {
                cr4: fsgsbase,
                ..clean()
            },
            controls {
                flags: 0x202,
                ..clean()
            },
            controls { fs: 1, ..clean() },
            controls { gs: 1, ..clean() },
            controls {
                kernel_gs: 1,
                ..clean()
            },
            controls {
                fs_selector: 0,
                ..clean()
            },
            controls {
                gs_selector: 0,
                ..clean()
            },
        ] {
            let before = snapshot(&value);
            assert_eq!(
                value.set(&entry, hardware, ids[0], 9),
                Err(tls_error::controls)
            );
            assert_eq!(
                value.get(&entry, hardware, ids[0]),
                Err(tls_error::controls)
            );
            assert_eq!(
                value.stage(&mut entry, hardware, ids[1], frame_b),
                Err(tls_error::controls)
            );
            assert_eq!(
                value.retire(&entry, hardware, ids[0]),
                Err(tls_error::controls)
            );
            assert_eq!(
                value.finish_ready(&entry, hardware),
                Err(tls_error::controls)
            );
            assert_eq!(entry, capsule::clean());
            assert_eq!(snapshot(&value), before);
            let mut observation = capsule {
                phase: captured,
                frame: frame_a,
                slot: 1,
                ..capsule::zero()
            };
            let old = observation;
            assert_eq!(
                value.consume(&mut observation, hardware, ids[0], frame_a),
                Err(tls_error::controls)
            );
            assert_eq!(observation, old);
            assert_eq!(snapshot(&value), before);
        }
    }

    #[test]
    fn staged_return_cannot_be_replayed_replaced_retired_or_finished() {
        let (mut value, mut entry, ids) = fixture();
        for frame in [0, 0x4000_0000, frame_a + 1, u64::MAX - 7] {
            assert_eq!(
                value.stage(&mut entry, clean(), ids[0], frame),
                Err(tls_error::frame)
            );
            assert_eq!(entry, capsule::clean());
        }
        value.stage(&mut entry, clean(), ids[0], frame_a).unwrap();
        let before = snapshot(&value);
        let capsule_before = entry;
        assert_eq!(
            value.stage(&mut entry, clean(), ids[1], frame_b),
            Err(tls_error::state)
        );
        assert_eq!(value.retire(&entry, clean(), ids[0]), Err(tls_error::state));
        assert_eq!(value.set(&entry, clean(), ids[0], 0), Err(tls_error::state));
        assert_eq!(value.finish_ready(&entry, clean()), Err(tls_error::state));
        assert_eq!(entry, capsule_before);
        assert_eq!(snapshot(&value), before);
    }

    #[test]
    fn task_switch_fault_retirement_and_fresh_session_preserve_exact_fs_owners() {
        let (mut value, mut entry, ids) = fixture();
        consume_initial(&mut value, &mut entry, ids[0], frame_a);
        value.set(&entry, clean(), ids[0], 0x4000_7100).unwrap();
        consume_initial(&mut value, &mut entry, ids[1], frame_b);
        assert_eq!(value.get(&entry, clean(), ids[1]), Ok(0));
        value.set(&entry, clean(), ids[1], 0x6003_b000).unwrap();
        for _ in 0..3 {
            consume_initial(&mut value, &mut entry, ids[0], frame_a);
            assert_eq!(value.get(&entry, clean(), ids[0]), Ok(0x4000_7100));
            consume_initial(&mut value, &mut entry, ids[1], frame_b);
            assert_eq!(value.get(&entry, clean(), ids[1]), Ok(0x6003_b000));
        }
        value.retire(&entry, clean(), ids[0]).unwrap();
        assert_eq!(value.tasks[0], task_state::empty());
        assert_eq!(
            value.stage(&mut entry, clean(), ids[0], frame_a),
            Err(tls_error::identity)
        );
        assert_eq!(
            value.retire(&entry, clean(), ids[0]),
            Err(tls_error::identity)
        );
        assert_eq!(value.finish_ready(&entry, clean()), Err(tls_error::state));
        consume_initial(&mut value, &mut entry, ids[1], frame_b);
        assert_eq!(value.get(&entry, clean(), ids[1]), Ok(0x6003_b000));
        value.retire(&entry, clean(), ids[1]).unwrap();
        value.finish_ready(&entry, clean()).unwrap();
        assert_eq!(value.tasks, [task_state::empty(); 2]);
        assert!(
            value
                .finish_ready(
                    &capsule {
                        phase: failed,
                        ..entry
                    },
                    clean()
                )
                .is_err()
        );
        // Numeric identities alone cannot carry FS state into a fresh owner.
        let mut fresh = state::new();
        fresh.prepare(ids, clean()).unwrap();
        consume_initial(&mut fresh, &mut entry, ids[0], frame_a);
        assert_eq!(fresh.get(&entry, clean(), ids[0]), Ok(0));
    }

    #[test]
    fn retired_records_and_finished_owner_are_literal_zero_bytes() {
        // Use nonzero identity components and FS values in both slots so a
        // stale inactive payload cannot accidentally satisfy this byte check.
        let ids = [identity(13, 21), identity(34, 55)];
        let mut value = state::new();
        value.prepare(ids, clean()).unwrap();
        let mut entry = capsule::clean();
        consume_initial(&mut value, &mut entry, ids[0], frame_a);
        value.set(&entry, clean(), ids[0], 0x1234_5678).unwrap();
        consume_initial(&mut value, &mut entry, ids[1], frame_b);
        value.set(&entry, clean(), ids[1], 0x2345_6789).unwrap();
        let peer = value.tasks[1];
        assert!(!value.is_cleared());
        value.retire(&entry, clean(), ids[0]).unwrap();
        assert_eq!(value.tasks[1], peer);
        assert!(all_bytes_zero(&value.tasks[0]));
        value.retire(&entry, clean(), ids[1]).unwrap();
        assert!(all_bytes_zero(&value.tasks[1]));
        value.finish_ready(&entry, clean()).unwrap();
        value.clear();
        assert!(all_bytes_zero(&value));
        assert!(value.is_cleared());
        assert_eq!(core::mem::size_of::<session>(), 96);
    }

    fn all_bytes_zero<T>(value: &T) -> bool {
        // SAFETY: Called only on the repr(C) all-u64 records above, whose exact
        // sizes assert no padding. The immutable borrow keeps every byte live.
        let bytes = core::ptr::from_ref(value).cast::<u8>();
        (0..core::mem::size_of::<T>())
            .all(|index| unsafe { ptr::read_volatile(bytes.add(index)) } == 0)
    }
}
