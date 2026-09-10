#![cfg_attr(not(test), allow(dead_code))]

//! Fixed-capacity, architecture-neutral scheduling state for bounded proofs.
//!
//! This module owns runnable order and failure-atomic task-state transitions.
//! Architecture code remains responsible for validating, saving, restoring,
//! and clearing the actual processor context before committing the matching
//! transition here.

use crate::circle::circle_table;
use crate::identity::task_identity;
use crate::task::{task_capacity, task_error, task_state, task_table};

pub(crate) const scheduler_capacity: usize = task_capacity;

const no_context: u8 = 0;
const initial_context: u8 = 1;
const saved_context: u8 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum scheduler_context {
    initial,
    saved,
}

impl scheduler_context {
    const fn encode(self) -> u8 {
        match self {
            Self::initial => initial_context,
            Self::saved => saved_context,
        }
    }

    const fn decode(value: u8) -> Option<Self> {
        match value {
            initial_context => Some(Self::initial),
            saved_context => Some(Self::saved),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum scheduler_error {
    invalid_capacity,
    capacity_exhausted,
    duplicate_task,
    task_not_admitted,
    no_current_task,
    wrong_current_task,
    no_runnable_task,
    no_runnable_peer,
    wrong_runnable_task,
    runnable_peer_present,
    dispatch_sequence_exhausted,
    preemption_sequence_exhausted,
    corrupt_state,
    task(task_error),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct scheduler_dispatch {
    task: task_identity,
    sequence: u64,
    context: scheduler_context,
}

impl scheduler_dispatch {
    pub(crate) const fn task(self) -> task_identity {
        self.task
    }

    pub(crate) const fn sequence(self) -> u64 {
        self.sequence
    }

    pub(crate) const fn context(self) -> scheduler_context {
        self.context
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct scheduler_preemption {
    task: task_identity,
    sequence: u64,
    dispatch: scheduler_dispatch,
}

impl scheduler_preemption {
    pub(crate) const fn task(self) -> task_identity {
        self.task
    }

    pub(crate) const fn sequence(self) -> u64 {
        self.sequence
    }

    pub(crate) const fn dispatch(self) -> scheduler_dispatch {
        self.dispatch
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct scheduler_fault {
    task: task_identity,
    dispatch: scheduler_dispatch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct scheduler_block {
    task: task_identity,
    dispatch: scheduler_dispatch,
}

impl scheduler_block {
    pub(crate) const fn task(self) -> task_identity {
        self.task
    }

    pub(crate) const fn dispatch(self) -> scheduler_dispatch {
        self.dispatch
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct scheduler_park {
    task: task_identity,
}

impl scheduler_park {
    pub(crate) const fn task(self) -> task_identity {
        self.task
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct scheduler_completion {
    task: task_identity,
    dispatch: scheduler_dispatch,
}

impl scheduler_completion {
    pub(crate) const fn task(self) -> task_identity {
        self.task
    }

    pub(crate) const fn dispatch(self) -> scheduler_dispatch {
        self.dispatch
    }
}

impl scheduler_fault {
    pub(crate) const fn task(self) -> task_identity {
        self.task
    }

    pub(crate) const fn dispatch(self) -> scheduler_dispatch {
        self.dispatch
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct scheduler_snapshot {
    capacity: usize,
    admitted: usize,
    runnable: usize,
    current: Option<task_identity>,
    next_dispatch_sequence: Option<u64>,
    next_preemption_sequence: Option<u64>,
}

impl scheduler_snapshot {
    pub(crate) const fn capacity(self) -> usize {
        self.capacity
    }

    pub(crate) const fn admitted(self) -> usize {
        self.admitted
    }

    pub(crate) const fn runnable(self) -> usize {
        self.runnable
    }

    pub(crate) const fn current(self) -> Option<task_identity> {
        self.current
    }

    pub(crate) const fn next_dispatch_sequence(self) -> Option<u64> {
        self.next_dispatch_sequence
    }

    pub(crate) const fn next_preemption_sequence(self) -> Option<u64> {
        self.next_preemption_sequence
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct scheduler_record {
    task: Option<task_identity>,
    context: u8,
}

impl scheduler_record {
    const fn empty() -> Self {
        Self {
            task: None,
            context: no_context,
        }
    }

    const fn new(task: task_identity) -> Self {
        Self {
            task: Some(task),
            context: initial_context,
        }
    }

    const fn context(self) -> Option<scheduler_context> {
        scheduler_context::decode(self.context)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct scheduler_table {
    capacity: usize,
    records: [scheduler_record; scheduler_capacity],
    queue: [Option<task_identity>; scheduler_capacity],
    queue_head: usize,
    queue_depth: usize,
    current: Option<task_identity>,
    next_dispatch_sequence: u64,
    dispatch_sequence_exhausted: bool,
    next_preemption_sequence: u64,
    preemption_sequence_exhausted: bool,
}

impl scheduler_table {
    pub(crate) fn new(capacity: usize) -> Result<Self, scheduler_error> {
        if capacity > scheduler_capacity {
            return Err(scheduler_error::invalid_capacity);
        }
        Ok(Self {
            capacity,
            records: [scheduler_record::empty(); scheduler_capacity],
            queue: [None; scheduler_capacity],
            queue_head: 0,
            queue_depth: 0,
            current: None,
            next_dispatch_sequence: 0,
            dispatch_sequence_exhausted: false,
            next_preemption_sequence: 0,
            preemption_sequence_exhausted: false,
        })
    }

    pub(crate) fn validate(&self, tasks: &task_table) -> Result<(), scheduler_error> {
        if self.is_structurally_valid(tasks) {
            Ok(())
        } else {
            Err(scheduler_error::corrupt_state)
        }
    }

    pub(crate) fn snapshot(
        &self,
        tasks: &task_table,
    ) -> Result<scheduler_snapshot, scheduler_error> {
        self.validate(tasks)?;
        Ok(scheduler_snapshot {
            capacity: self.capacity,
            admitted: self.active_count(),
            runnable: self.queue_depth,
            current: self.current,
            next_dispatch_sequence: available_sequence(
                self.next_dispatch_sequence,
                self.dispatch_sequence_exhausted,
            ),
            next_preemption_sequence: available_sequence(
                self.next_preemption_sequence,
                self.preemption_sequence_exhausted,
            ),
        })
    }

    pub(crate) fn context(
        &self,
        tasks: &task_table,
        identity: task_identity,
    ) -> Result<scheduler_context, scheduler_error> {
        self.validate(tasks)?;
        self.record(identity)
            .and_then(scheduler_record::context)
            .ok_or(scheduler_error::task_not_admitted)
    }

    pub(crate) fn admit(
        &mut self,
        circles: &mut circle_table,
        tasks: &mut task_table,
        identity: task_identity,
    ) -> Result<(), scheduler_error> {
        self.validate(tasks)?;
        if self.record(identity).is_some() {
            return Err(scheduler_error::duplicate_task);
        }
        let snapshot = tasks.snapshot(identity).map_err(scheduler_error::task)?;
        if snapshot.state() != task_state::ready {
            return Err(scheduler_error::task(task_error::invalid_state));
        }
        if snapshot.context_attached() {
            return Err(scheduler_error::task(task_error::context_already_attached));
        }
        if self.active_count() == self.capacity || self.queue_depth == self.capacity {
            return Err(scheduler_error::capacity_exhausted);
        }
        let record_slot = self
            .records
            .iter()
            .position(|record| record.task.is_none())
            .ok_or(scheduler_error::corrupt_state)?;
        let queue_slot = self.queue_tail().ok_or(scheduler_error::corrupt_state)?;

        tasks
            .attach_context(circles, identity)
            .map_err(scheduler_error::task)?;
        self.records[record_slot] = scheduler_record::new(identity);
        self.queue[queue_slot] = Some(identity);
        self.queue_depth += 1;
        debug_assert!(self.is_structurally_valid(tasks));
        Ok(())
    }

    pub(crate) fn start_next(
        &mut self,
        tasks: &mut task_table,
    ) -> Result<scheduler_dispatch, scheduler_error> {
        self.validate(tasks)?;
        if self.current.is_some() {
            return Err(scheduler_error::wrong_current_task);
        }
        let next = self
            .queue_front()
            .ok_or(scheduler_error::no_runnable_task)?;
        let context = self
            .record(next)
            .and_then(scheduler_record::context)
            .ok_or(scheduler_error::corrupt_state)?;
        let sequence = issued_sequence(
            self.next_dispatch_sequence,
            self.dispatch_sequence_exhausted,
        )
        .ok_or(scheduler_error::dispatch_sequence_exhausted)?;

        tasks.dispatch(next).map_err(scheduler_error::task)?;
        self.pop_queue();
        self.current = Some(next);
        self.commit_dispatch_sequence(sequence);
        debug_assert!(self.is_structurally_valid(tasks));
        Ok(scheduler_dispatch {
            task: next,
            sequence: sequence.issued,
            context,
        })
    }

    pub(crate) fn preempt_current(
        &mut self,
        tasks: &mut task_table,
        current: task_identity,
    ) -> Result<scheduler_preemption, scheduler_error> {
        self.validate(tasks)?;
        self.require_current(current)?;
        let next = self
            .queue_front()
            .ok_or(scheduler_error::no_runnable_peer)?;
        let next_context = self
            .record(next)
            .and_then(scheduler_record::context)
            .ok_or(scheduler_error::corrupt_state)?;
        let preemption_sequence = issued_sequence(
            self.next_preemption_sequence,
            self.preemption_sequence_exhausted,
        )
        .ok_or(scheduler_error::preemption_sequence_exhausted)?;
        let dispatch_sequence = issued_sequence(
            self.next_dispatch_sequence,
            self.dispatch_sequence_exhausted,
        )
        .ok_or(scheduler_error::dispatch_sequence_exhausted)?;

        tasks
            .suspend_and_dispatch(current, next)
            .map_err(scheduler_error::task)?;
        self.pop_queue();
        self.push_queue(current);
        self.record_mut(current)
            .expect("validated current scheduler record")
            .context = scheduler_context::saved.encode();
        self.current = Some(next);
        self.commit_preemption_sequence(preemption_sequence);
        self.commit_dispatch_sequence(dispatch_sequence);
        debug_assert!(self.is_structurally_valid(tasks));
        Ok(scheduler_preemption {
            task: current,
            sequence: preemption_sequence.issued,
            dispatch: scheduler_dispatch {
                task: next,
                sequence: dispatch_sequence.issued,
                context: next_context,
            },
        })
    }

    /// Block the exact current task and dispatch the exact runnable head.
    pub(crate) fn block_current_and_dispatch(
        &mut self,
        tasks: &mut task_table,
        current: task_identity,
        next: task_identity,
    ) -> Result<scheduler_block, scheduler_error> {
        self.validate(tasks)?;
        self.require_current(current)?;
        let runnable = self
            .queue_front()
            .ok_or(scheduler_error::no_runnable_peer)?;
        if runnable != next {
            return Err(scheduler_error::wrong_runnable_task);
        }
        let next_context = self
            .record(next)
            .and_then(scheduler_record::context)
            .ok_or(scheduler_error::corrupt_state)?;
        let dispatch_sequence = issued_sequence(
            self.next_dispatch_sequence,
            self.dispatch_sequence_exhausted,
        )
        .ok_or(scheduler_error::dispatch_sequence_exhausted)?;

        tasks
            .block_and_dispatch(current, next)
            .map_err(scheduler_error::task)?;
        self.pop_queue();
        self.record_mut(current)
            .expect("validated current scheduler record")
            .context = scheduler_context::saved.encode();
        self.current = Some(next);
        self.commit_dispatch_sequence(dispatch_sequence);
        debug_assert!(self.is_structurally_valid(tasks));
        Ok(scheduler_block {
            task: current,
            dispatch: scheduler_dispatch {
                task: next,
                sequence: dispatch_sequence.issued,
                context: next_context,
            },
        })
    }

    /// Park the exact current task after proving that no runnable peer exists.
    pub(crate) fn park_current(
        &mut self,
        tasks: &mut task_table,
        current: task_identity,
    ) -> Result<scheduler_park, scheduler_error> {
        self.validate(tasks)?;
        self.require_current(current)?;
        if self.queue_depth != 0 {
            return Err(scheduler_error::runnable_peer_present);
        }

        tasks
            .park_scheduled(current)
            .map_err(scheduler_error::task)?;
        self.record_mut(current)
            .expect("validated current scheduler record")
            .context = scheduler_context::saved.encode();
        self.current = None;
        debug_assert!(self.is_structurally_valid(tasks));
        Ok(scheduler_park { task: current })
    }

    pub(crate) fn fault_current(
        &mut self,
        tasks: &mut task_table,
        current: task_identity,
    ) -> Result<scheduler_fault, scheduler_error> {
        self.validate(tasks)?;
        self.require_current(current)?;
        let next = self
            .queue_front()
            .ok_or(scheduler_error::no_runnable_peer)?;
        let next_context = self
            .record(next)
            .and_then(scheduler_record::context)
            .ok_or(scheduler_error::corrupt_state)?;
        let dispatch_sequence = issued_sequence(
            self.next_dispatch_sequence,
            self.dispatch_sequence_exhausted,
        )
        .ok_or(scheduler_error::dispatch_sequence_exhausted)?;

        tasks
            .fault_and_dispatch(current, next)
            .map_err(scheduler_error::task)?;
        self.pop_queue();
        self.record_mut(current)
            .expect("validated current scheduler record")
            .context = scheduler_context::saved.encode();
        self.current = Some(next);
        self.commit_dispatch_sequence(dispatch_sequence);
        debug_assert!(self.is_structurally_valid(tasks));
        Ok(scheduler_fault {
            task: current,
            dispatch: scheduler_dispatch {
                task: next,
                sequence: dispatch_sequence.issued,
                context: next_context,
            },
        })
    }

    /// Fault the exact current task and directly wake one exact blocked task.
    pub(crate) fn fault_current_and_wake(
        &mut self,
        tasks: &mut task_table,
        current: task_identity,
        wake: task_identity,
    ) -> Result<scheduler_fault, scheduler_error> {
        self.validate(tasks)?;
        self.require_current(current)?;
        let wake_context = self.preflight_direct_wake(tasks, current, wake)?;
        let dispatch_sequence = issued_sequence(
            self.next_dispatch_sequence,
            self.dispatch_sequence_exhausted,
        )
        .ok_or(scheduler_error::dispatch_sequence_exhausted)?;

        tasks
            .fault_and_wake(current, wake)
            .map_err(scheduler_error::task)?;
        self.record_mut(current)
            .expect("validated current scheduler record")
            .context = scheduler_context::saved.encode();
        self.current = Some(wake);
        self.commit_dispatch_sequence(dispatch_sequence);
        debug_assert!(self.is_structurally_valid(tasks));
        Ok(scheduler_fault {
            task: current,
            dispatch: scheduler_dispatch {
                task: wake,
                sequence: dispatch_sequence.issued,
                context: wake_context,
            },
        })
    }

    /// Complete the exact current task and directly wake one exact blocked task.
    pub(crate) fn complete_current_and_wake(
        &mut self,
        tasks: &mut task_table,
        current: task_identity,
        wake: task_identity,
    ) -> Result<scheduler_completion, scheduler_error> {
        self.validate(tasks)?;
        self.require_current(current)?;
        let wake_context = self.preflight_direct_wake(tasks, current, wake)?;
        let dispatch_sequence = issued_sequence(
            self.next_dispatch_sequence,
            self.dispatch_sequence_exhausted,
        )
        .ok_or(scheduler_error::dispatch_sequence_exhausted)?;

        tasks
            .complete_and_wake(current, wake)
            .map_err(scheduler_error::task)?;
        self.record_mut(current)
            .expect("validated current scheduler record")
            .context = scheduler_context::saved.encode();
        self.current = Some(wake);
        self.commit_dispatch_sequence(dispatch_sequence);
        debug_assert!(self.is_structurally_valid(tasks));
        Ok(scheduler_completion {
            task: current,
            dispatch: scheduler_dispatch {
                task: wake,
                sequence: dispatch_sequence.issued,
                context: wake_context,
            },
        })
    }

    pub(crate) fn complete_current(
        &mut self,
        tasks: &mut task_table,
        current: task_identity,
    ) -> Result<(), scheduler_error> {
        self.validate(tasks)?;
        self.require_current(current)?;
        if self.queue_depth != 0 {
            return Err(scheduler_error::runnable_peer_present);
        }

        tasks
            .complete_scheduled(current)
            .map_err(scheduler_error::task)?;
        self.record_mut(current)
            .expect("validated current scheduler record")
            .context = scheduler_context::saved.encode();
        self.current = None;
        debug_assert!(self.is_structurally_valid(tasks));
        Ok(())
    }

    pub(crate) fn withdraw_terminal_context(
        &mut self,
        circles: &mut circle_table,
        tasks: &mut task_table,
        identity: task_identity,
    ) -> Result<scheduler_context, scheduler_error> {
        self.validate(tasks)?;
        let record_slot = self
            .record_index(identity)
            .ok_or(scheduler_error::task_not_admitted)?;
        let context = self.records[record_slot]
            .context()
            .ok_or(scheduler_error::corrupt_state)?;
        let snapshot = tasks.snapshot(identity).map_err(scheduler_error::task)?;
        if !snapshot.state().is_terminal() {
            return Err(scheduler_error::task(task_error::invalid_state));
        }

        tasks
            .withdraw_context(circles, identity)
            .map_err(scheduler_error::task)?;
        self.records[record_slot] = scheduler_record::empty();
        debug_assert!(self.is_structurally_valid(tasks));
        Ok(context)
    }

    fn is_structurally_valid(&self, tasks: &task_table) -> bool {
        if self.capacity > scheduler_capacity
            || self.queue_depth > self.capacity
            || (self.capacity == 0 && (self.queue_head != 0 || self.queue_depth != 0))
            || (self.capacity != 0 && self.queue_head >= self.capacity)
            || (self.dispatch_sequence_exhausted && self.next_dispatch_sequence != u64::MAX)
            || (self.preemption_sequence_exhausted && self.next_preemption_sequence != u64::MAX)
        {
            return false;
        }

        let active_count = self.active_count();
        if active_count > self.capacity || tasks.attached_context_count() != active_count {
            return false;
        }

        for (index, queued) in self.queue.iter().enumerate() {
            let expected_live = index < self.capacity
                && (0..self.queue_depth).any(|offset| self.queue_index(offset) == Some(index));
            if queued.is_some() != expected_live {
                return false;
            }
        }

        for (first, record) in self.records.iter().enumerate() {
            let Some(identity) = record.task else {
                if record.context != no_context {
                    return false;
                }
                continue;
            };
            let Some(context) = record.context() else {
                return false;
            };
            if self.records[first + 1..]
                .iter()
                .any(|other| other.task == Some(identity))
            {
                return false;
            }
            let Ok(snapshot) = tasks.snapshot(identity) else {
                return false;
            };
            if !snapshot.context_attached() {
                return false;
            }
            let queue_occurrences = self
                .queue
                .iter()
                .filter(|queued| **queued == Some(identity))
                .count();
            let is_current = self.current == Some(identity);
            let placement_valid = match snapshot.state() {
                task_state::ready => {
                    context == scheduler_context::initial && queue_occurrences == 1 && !is_current
                }
                task_state::suspended => {
                    context == scheduler_context::saved && queue_occurrences == 1 && !is_current
                }
                task_state::blocked => {
                    context == scheduler_context::saved && queue_occurrences == 0 && !is_current
                }
                task_state::running => queue_occurrences == 0 && is_current,
                task_state::faulted | task_state::exited => {
                    context == scheduler_context::saved && queue_occurrences == 0 && !is_current
                }
            };
            if !placement_valid {
                return false;
            }
        }

        if let Some(current) = self.current
            && self.record(current).is_none()
        {
            return false;
        }
        self.queue
            .iter()
            .flatten()
            .all(|identity| self.record(*identity).is_some())
    }

    fn require_current(&self, identity: task_identity) -> Result<(), scheduler_error> {
        match self.current {
            None => Err(scheduler_error::no_current_task),
            Some(current) if current != identity => Err(scheduler_error::wrong_current_task),
            Some(_) => Ok(()),
        }
    }

    fn preflight_direct_wake(
        &self,
        tasks: &task_table,
        current: task_identity,
        wake: task_identity,
    ) -> Result<scheduler_context, scheduler_error> {
        if current == wake {
            return Err(scheduler_error::task(task_error::same_task));
        }
        if self.queue_depth != 0 {
            return Err(scheduler_error::runnable_peer_present);
        }
        let wake_record = self
            .record(wake)
            .ok_or(scheduler_error::task_not_admitted)?;
        let wake_context = wake_record
            .context()
            .ok_or(scheduler_error::corrupt_state)?;
        if wake_context != scheduler_context::saved {
            return Err(scheduler_error::corrupt_state);
        }
        let wake_snapshot = tasks.snapshot(wake).map_err(scheduler_error::task)?;
        if wake_snapshot.state() != task_state::blocked {
            return Err(scheduler_error::task(task_error::invalid_state));
        }
        Ok(wake_context)
    }

    fn active_count(&self) -> usize {
        self.records
            .iter()
            .filter(|record| record.task.is_some())
            .count()
    }

    fn record(&self, identity: task_identity) -> Option<scheduler_record> {
        self.record_index(identity).map(|index| self.records[index])
    }

    fn record_mut(&mut self, identity: task_identity) -> Option<&mut scheduler_record> {
        let index = self.record_index(identity)?;
        self.records.get_mut(index)
    }

    fn record_index(&self, identity: task_identity) -> Option<usize> {
        self.records
            .iter()
            .position(|record| record.task == Some(identity))
    }

    fn queue_front(&self) -> Option<task_identity> {
        if self.queue_depth == 0 {
            None
        } else {
            self.queue[self.queue_head]
        }
    }

    fn queue_tail(&self) -> Option<usize> {
        self.queue_index(self.queue_depth)
    }

    fn queue_index(&self, offset: usize) -> Option<usize> {
        if self.capacity == 0 {
            None
        } else {
            Some((self.queue_head + offset) % self.capacity)
        }
    }

    fn pop_queue(&mut self) {
        debug_assert!(self.queue_depth != 0 && self.capacity != 0);
        self.queue[self.queue_head] = None;
        self.queue_head = (self.queue_head + 1) % self.capacity;
        self.queue_depth -= 1;
    }

    fn push_queue(&mut self, identity: task_identity) {
        debug_assert!(self.queue_depth < self.capacity);
        let tail = self.queue_tail().expect("nonzero validated queue capacity");
        debug_assert!(self.queue[tail].is_none());
        self.queue[tail] = Some(identity);
        self.queue_depth += 1;
    }

    fn commit_dispatch_sequence(&mut self, sequence: sequence_issue) {
        self.next_dispatch_sequence = sequence.next;
        self.dispatch_sequence_exhausted = sequence.exhausted;
    }

    fn commit_preemption_sequence(&mut self, sequence: sequence_issue) {
        self.next_preemption_sequence = sequence.next;
        self.preemption_sequence_exhausted = sequence.exhausted;
    }
}

#[derive(Clone, Copy)]
struct sequence_issue {
    issued: u64,
    next: u64,
    exhausted: bool,
}

const fn issued_sequence(next: u64, exhausted: bool) -> Option<sequence_issue> {
    if exhausted {
        return None;
    }
    Some(if next == u64::MAX {
        sequence_issue {
            issued: next,
            next,
            exhausted: true,
        }
    } else {
        sequence_issue {
            issued: next,
            next: next + 1,
            exhausted: false,
        }
    })
}

const fn available_sequence(next: u64, exhausted: bool) -> Option<u64> {
    if exhausted { None } else { Some(next) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circle::circle_table;
    use crate::identity::{fixture_principal_id, task_id};
    use crate::task::{synthetic_origin_metadata, task_binding, task_bounds};

    fn bounds() -> task_bounds {
        task_bounds::new(0x1000, 0x2000, 0x1000, 0x3000, 0x4000, 0x4000).expect("task bounds")
    }

    fn create_task(
        circles: &mut circle_table,
        tasks: &mut task_table,
        principal: u64,
    ) -> task_identity {
        let circle = circles.create().expect("circle");
        tasks
            .create(
                circles,
                task_binding::new(
                    circle,
                    fixture_principal_id::new(principal).expect("principal"),
                    synthetic_origin_metadata::human_role_fixture,
                    bounds(),
                ),
            )
            .expect("task")
    }

    fn two_tasks() -> (circle_table, task_table, task_identity, task_identity) {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let first = create_task(&mut circles, &mut tasks, 1);
        let second = create_task(&mut circles, &mut tasks, 2);
        (circles, tasks, first, second)
    }

    #[test]
    fn capacity_is_bounded_and_zero_capacity_is_inert() {
        assert_eq!(
            scheduler_table::new(scheduler_capacity + 1),
            Err(scheduler_error::invalid_capacity)
        );
        let (mut circles, mut tasks, first, _) = two_tasks();
        let mut scheduler = scheduler_table::new(0).expect("zero capacity");
        let before = scheduler.clone();

        assert_eq!(
            scheduler.admit(&mut circles, &mut tasks, first),
            Err(scheduler_error::capacity_exhausted)
        );
        assert_eq!(scheduler, before);
        assert!(!tasks.snapshot(first).expect("task").context_attached());
        assert_eq!(
            scheduler.start_next(&mut tasks),
            Err(scheduler_error::no_runnable_task)
        );
        assert!(scheduler.validate(&tasks).is_ok());

        tasks.start(first).expect("ordinary start");
        tasks.exit(first).expect("ordinary exit");
        tasks
            .destroy(&mut circles, first)
            .expect("ordinary destroy");
    }

    #[test]
    fn two_task_round_robin_fault_and_completion_are_exact() {
        let (mut circles, mut tasks, first, second) = two_tasks();
        let mut scheduler = scheduler_table::new(2).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("admit first");
        scheduler
            .admit(&mut circles, &mut tasks, second)
            .expect("admit second");

        let first_dispatch = scheduler.start_next(&mut tasks).expect("start first");
        assert_eq!(first_dispatch.task(), first);
        assert_eq!(first_dispatch.sequence(), 0);
        assert_eq!(first_dispatch.context(), scheduler_context::initial);

        let first_preemption = scheduler
            .preempt_current(&mut tasks, first)
            .expect("preempt first");
        assert_eq!(first_preemption.task(), first);
        assert_eq!(first_preemption.sequence(), 0);
        assert_eq!(first_preemption.dispatch().task(), second);
        assert_eq!(first_preemption.dispatch().sequence(), 1);
        assert_eq!(
            first_preemption.dispatch().context(),
            scheduler_context::initial
        );
        assert_eq!(
            tasks.snapshot(first).expect("first").state(),
            task_state::suspended
        );

        let second_preemption = scheduler
            .preempt_current(&mut tasks, second)
            .expect("preempt second");
        assert_eq!(second_preemption.sequence(), 1);
        assert_eq!(second_preemption.dispatch().task(), first);
        assert_eq!(second_preemption.dispatch().sequence(), 2);
        assert_eq!(
            second_preemption.dispatch().context(),
            scheduler_context::saved
        );

        let fault = scheduler
            .fault_current(&mut tasks, first)
            .expect("fault first");
        assert_eq!(fault.task(), first);
        assert_eq!(fault.dispatch().task(), second);
        assert_eq!(fault.dispatch().sequence(), 3);
        assert_eq!(fault.dispatch().context(), scheduler_context::saved);
        assert_eq!(
            tasks.snapshot(first).expect("first").state(),
            task_state::faulted
        );
        assert_eq!(
            tasks.snapshot(second).expect("second").state(),
            task_state::running
        );

        scheduler
            .complete_current(&mut tasks, second)
            .expect("complete peer");
        assert_eq!(
            tasks.snapshot(second).expect("second").state(),
            task_state::exited
        );
        assert_eq!(
            scheduler.context(&tasks, first),
            Ok(scheduler_context::saved)
        );
        assert_eq!(
            scheduler.context(&tasks, second),
            Ok(scheduler_context::saved)
        );

        assert_eq!(
            scheduler
                .withdraw_terminal_context(&mut circles, &mut tasks, first)
                .expect("withdraw fault context"),
            scheduler_context::saved
        );
        assert_eq!(
            scheduler
                .withdraw_terminal_context(&mut circles, &mut tasks, second)
                .expect("withdraw exit context"),
            scheduler_context::saved
        );
        tasks.destroy(&mut circles, first).expect("destroy faulted");
        tasks.destroy(&mut circles, second).expect("destroy exited");
        let snapshot = scheduler.snapshot(&tasks).expect("empty scheduler");
        assert_eq!(snapshot.capacity(), 2);
        assert_eq!(snapshot.admitted(), 0);
        assert_eq!(snapshot.runnable(), 0);
        assert_eq!(snapshot.current(), None);
        assert_eq!(snapshot.next_dispatch_sequence(), Some(4));
        assert_eq!(snapshot.next_preemption_sequence(), Some(2));
    }

    #[test]
    fn admission_rejects_duplicate_stale_and_capacity_without_mutation() {
        let (mut circles, mut tasks, first, second) = two_tasks();
        let mut scheduler = scheduler_table::new(1).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("admit first");
        let before = scheduler.clone();

        assert_eq!(
            scheduler.admit(&mut circles, &mut tasks, first),
            Err(scheduler_error::duplicate_task)
        );
        assert_eq!(scheduler, before);
        assert_eq!(
            scheduler.admit(&mut circles, &mut tasks, second),
            Err(scheduler_error::capacity_exhausted)
        );
        assert_eq!(scheduler, before);
        assert!(!tasks.snapshot(second).expect("second").context_attached());

        tasks.start(second).expect("ordinary start");
        tasks.exit(second).expect("ordinary exit");
        tasks
            .destroy(&mut circles, second)
            .expect("destroy ordinary task");
        assert_eq!(
            scheduler.admit(&mut circles, &mut tasks, second),
            Err(scheduler_error::task(task_error::stale_identity))
        );
        assert_eq!(scheduler, before);
    }

    #[test]
    fn wrong_current_and_missing_peer_fail_without_mutation() {
        let (mut circles, mut tasks, first, second) = two_tasks();
        let mut scheduler = scheduler_table::new(2).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("admit first");
        scheduler.start_next(&mut tasks).expect("start first");
        let before = scheduler.clone();
        let first_before = tasks.snapshot(first).expect("first");

        assert_eq!(
            scheduler.preempt_current(&mut tasks, second),
            Err(scheduler_error::wrong_current_task)
        );
        assert_eq!(
            scheduler.preempt_current(&mut tasks, first),
            Err(scheduler_error::no_runnable_peer)
        );
        assert_eq!(
            scheduler.fault_current(&mut tasks, first),
            Err(scheduler_error::no_runnable_peer)
        );
        assert_eq!(scheduler, before);
        assert_eq!(tasks.snapshot(first), Ok(first_before));
    }

    #[test]
    fn completion_refuses_to_abandon_a_runnable_peer() {
        let (mut circles, mut tasks, first, second) = two_tasks();
        let mut scheduler = scheduler_table::new(2).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("first");
        scheduler
            .admit(&mut circles, &mut tasks, second)
            .expect("second");
        scheduler.start_next(&mut tasks).expect("start first");
        let before = scheduler.clone();
        let first_before = tasks.snapshot(first).expect("first");

        assert_eq!(
            scheduler.complete_current(&mut tasks, first),
            Err(scheduler_error::runnable_peer_present)
        );
        assert_eq!(scheduler, before);
        assert_eq!(tasks.snapshot(first), Ok(first_before));
    }

    #[test]
    fn queue_indexes_wrap_without_changing_round_robin_order() {
        let (mut circles, mut tasks, first, second) = two_tasks();
        let mut scheduler = scheduler_table::new(2).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("first");
        scheduler
            .admit(&mut circles, &mut tasks, second)
            .expect("second");
        assert_eq!(
            scheduler.start_next(&mut tasks).expect("start").task(),
            first
        );

        for expected in [second, first, second, first, second, first] {
            let current = scheduler.current.expect("current");
            let switched = scheduler
                .preempt_current(&mut tasks, current)
                .expect("preemption");
            assert_eq!(switched.dispatch().task(), expected);
        }
        assert_eq!(scheduler.queue_head, 1);
        assert!(scheduler.validate(&tasks).is_ok());
    }

    #[test]
    fn sequence_exhaustion_is_nonwrapping_and_failure_atomic() {
        let (mut circles, mut tasks, first, second) = two_tasks();
        let mut scheduler = scheduler_table::new(2).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("first");
        scheduler
            .admit(&mut circles, &mut tasks, second)
            .expect("second");
        scheduler.next_dispatch_sequence = u64::MAX;
        let dispatch = scheduler.start_next(&mut tasks).expect("last dispatch");
        assert_eq!(dispatch.sequence(), u64::MAX);
        assert_eq!(
            scheduler
                .snapshot(&tasks)
                .expect("snapshot")
                .next_dispatch_sequence(),
            None
        );
        let before = scheduler.clone();
        let first_before = tasks.snapshot(first).expect("first");
        let second_before = tasks.snapshot(second).expect("second");
        assert_eq!(
            scheduler.preempt_current(&mut tasks, first),
            Err(scheduler_error::dispatch_sequence_exhausted)
        );
        assert_eq!(scheduler, before);
        assert_eq!(tasks.snapshot(first), Ok(first_before));
        assert_eq!(tasks.snapshot(second), Ok(second_before));

        let (mut circles, mut tasks, first, second) = two_tasks();
        let mut scheduler = scheduler_table::new(2).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("first");
        scheduler
            .admit(&mut circles, &mut tasks, second)
            .expect("second");
        scheduler.start_next(&mut tasks).expect("start");
        scheduler.next_preemption_sequence = u64::MAX;
        let last = scheduler
            .preempt_current(&mut tasks, first)
            .expect("last preemption");
        assert_eq!(last.sequence(), u64::MAX);
        let before = scheduler.clone();
        assert_eq!(
            scheduler.preempt_current(&mut tasks, second),
            Err(scheduler_error::preemption_sequence_exhausted)
        );
        assert_eq!(scheduler, before);
    }

    #[test]
    fn malformed_queue_record_and_sequence_topology_fail_closed() {
        let (mut circles, mut tasks, first, second) = two_tasks();
        let mut scheduler = scheduler_table::new(2).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("first");
        scheduler
            .admit(&mut circles, &mut tasks, second)
            .expect("second");

        let mut malformed = scheduler.clone();
        malformed.queue_depth = 3;
        assert_eq!(
            malformed.validate(&tasks),
            Err(scheduler_error::corrupt_state)
        );

        let mut malformed = scheduler.clone();
        malformed.queue[1] = None;
        assert_eq!(
            malformed.validate(&tasks),
            Err(scheduler_error::corrupt_state)
        );

        let mut malformed = scheduler.clone();
        malformed.queue[1] = Some(first);
        assert_eq!(
            malformed.validate(&tasks),
            Err(scheduler_error::corrupt_state)
        );

        let mut malformed = scheduler.clone();
        malformed.records[0].context = 7;
        assert_eq!(
            malformed.validate(&tasks),
            Err(scheduler_error::corrupt_state)
        );

        let mut malformed = scheduler.clone();
        malformed.dispatch_sequence_exhausted = true;
        assert_eq!(
            malformed.validate(&tasks),
            Err(scheduler_error::corrupt_state)
        );

        let mut malformed = scheduler.clone();
        malformed.preemption_sequence_exhausted = true;
        assert_eq!(
            malformed.validate(&tasks),
            Err(scheduler_error::corrupt_state)
        );

        let stale_task = task_id::try_from_parts(first.task().slot(), 2).expect("stale task");
        let stale = task_identity::new(stale_task, first.circle());
        let mut malformed = scheduler;
        malformed.records[0].task = Some(stale);
        malformed.queue[0] = Some(stale);
        assert_eq!(
            malformed.validate(&tasks),
            Err(scheduler_error::corrupt_state)
        );
    }

    #[test]
    fn terminal_context_must_be_withdrawn_once_before_task_destruction() {
        let (mut circles, mut tasks, first, _) = two_tasks();
        let mut scheduler = scheduler_table::new(1).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("admit");
        scheduler.start_next(&mut tasks).expect("start");
        scheduler
            .complete_current(&mut tasks, first)
            .expect("complete");
        assert_eq!(
            tasks.destroy(&mut circles, first),
            Err(task_error::context_still_attached)
        );
        scheduler
            .withdraw_terminal_context(&mut circles, &mut tasks, first)
            .expect("withdraw");
        let before = scheduler.clone();
        assert_eq!(
            scheduler.withdraw_terminal_context(&mut circles, &mut tasks, first),
            Err(scheduler_error::task_not_admitted)
        );
        assert_eq!(scheduler, before);
        tasks.destroy(&mut circles, first).expect("destroy task");
    }

    #[test]
    fn block_dispatch_and_completion_wake_are_exact() {
        let (mut circles, mut tasks, first, second) = two_tasks();
        let mut scheduler = scheduler_table::new(2).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("admit first");
        scheduler
            .admit(&mut circles, &mut tasks, second)
            .expect("admit second");
        assert_eq!(
            scheduler.start_next(&mut tasks).expect("start").task(),
            first
        );

        let blocked = scheduler
            .block_current_and_dispatch(&mut tasks, first, second)
            .expect("block and dispatch");
        assert_eq!(blocked.task(), first);
        assert_eq!(blocked.dispatch().task(), second);
        assert_eq!(blocked.dispatch().sequence(), 1);
        assert_eq!(blocked.dispatch().context(), scheduler_context::initial);
        assert_eq!(
            tasks.snapshot(first).expect("blocked first").state(),
            task_state::blocked
        );
        assert_eq!(
            scheduler.context(&tasks, first),
            Ok(scheduler_context::saved)
        );
        let blocked_snapshot = scheduler.snapshot(&tasks).expect("blocked topology");
        assert_eq!(blocked_snapshot.admitted(), 2);
        assert_eq!(blocked_snapshot.runnable(), 0);
        assert_eq!(blocked_snapshot.current(), Some(second));

        let completion = scheduler
            .complete_current_and_wake(&mut tasks, second, first)
            .expect("complete and wake");
        assert_eq!(completion.task(), second);
        assert_eq!(completion.dispatch().task(), first);
        assert_eq!(completion.dispatch().sequence(), 2);
        assert_eq!(completion.dispatch().context(), scheduler_context::saved);
        assert_eq!(
            tasks.snapshot(second).expect("completed second").state(),
            task_state::exited
        );
        assert_eq!(
            tasks.snapshot(first).expect("woken first").state(),
            task_state::running
        );
        assert_eq!(
            scheduler
                .snapshot(&tasks)
                .expect("woken topology")
                .current(),
            Some(first)
        );
    }

    #[test]
    fn park_then_fault_wake_preserves_supervisor_context() {
        let (mut circles, mut tasks, supervisor, vessel) = two_tasks();
        let mut scheduler = scheduler_table::new(2).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, supervisor)
            .expect("admit supervisor");
        scheduler.start_next(&mut tasks).expect("start supervisor");

        let parked = scheduler
            .park_current(&mut tasks, supervisor)
            .expect("park supervisor");
        assert_eq!(parked.task(), supervisor);
        assert_eq!(
            tasks
                .snapshot(supervisor)
                .expect("parked supervisor")
                .state(),
            task_state::blocked
        );
        assert_eq!(
            scheduler
                .snapshot(&tasks)
                .expect("parked topology")
                .current(),
            None
        );
        assert_eq!(
            scheduler.context(&tasks, supervisor),
            Ok(scheduler_context::saved)
        );

        scheduler
            .admit(&mut circles, &mut tasks, vessel)
            .expect("admit vessel");
        let vessel_dispatch = scheduler.start_next(&mut tasks).expect("start vessel");
        assert_eq!(vessel_dispatch.task(), vessel);
        assert_eq!(vessel_dispatch.sequence(), 1);
        let fault = scheduler
            .fault_current_and_wake(&mut tasks, vessel, supervisor)
            .expect("fault vessel and wake supervisor");
        assert_eq!(fault.task(), vessel);
        assert_eq!(fault.dispatch().task(), supervisor);
        assert_eq!(fault.dispatch().sequence(), 2);
        assert_eq!(fault.dispatch().context(), scheduler_context::saved);
        assert_eq!(
            tasks.snapshot(vessel).expect("faulted vessel").state(),
            task_state::faulted
        );
        assert_eq!(
            tasks
                .snapshot(supervisor)
                .expect("running supervisor")
                .state(),
            task_state::running
        );
        assert!(scheduler.validate(&tasks).is_ok());
    }

    #[test]
    fn blocked_transitions_reject_wrong_topology_without_mutation() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let first = create_task(&mut circles, &mut tasks, 1);
        let second = create_task(&mut circles, &mut tasks, 2);
        let third = create_task(&mut circles, &mut tasks, 3);
        let mut scheduler = scheduler_table::new(3).expect("scheduler");
        for identity in [first, second] {
            scheduler
                .admit(&mut circles, &mut tasks, identity)
                .expect("admit task");
        }
        scheduler.start_next(&mut tasks).expect("start first");
        let before = scheduler.clone();
        let first_before = tasks.snapshot(first).expect("first");
        let second_before = tasks.snapshot(second).expect("second");

        assert_eq!(
            scheduler.block_current_and_dispatch(&mut tasks, first, third),
            Err(scheduler_error::wrong_runnable_task)
        );
        assert_eq!(
            scheduler.park_current(&mut tasks, first),
            Err(scheduler_error::runnable_peer_present)
        );
        assert_eq!(scheduler, before);
        assert_eq!(tasks.snapshot(first), Ok(first_before));
        assert_eq!(tasks.snapshot(second), Ok(second_before));

        scheduler
            .block_current_and_dispatch(&mut tasks, first, second)
            .expect("block first");
        scheduler
            .admit(&mut circles, &mut tasks, third)
            .expect("admit third");
        let before = scheduler.clone();
        let first_before = tasks.snapshot(first).expect("blocked first");
        let second_before = tasks.snapshot(second).expect("running second");
        let third_before = tasks.snapshot(third).expect("ready third");

        assert_eq!(
            scheduler.fault_current_and_wake(&mut tasks, second, first),
            Err(scheduler_error::runnable_peer_present)
        );
        assert_eq!(
            scheduler.complete_current_and_wake(&mut tasks, second, first),
            Err(scheduler_error::runnable_peer_present)
        );
        assert_eq!(scheduler, before);
        assert_eq!(tasks.snapshot(first), Ok(first_before));
        assert_eq!(tasks.snapshot(second), Ok(second_before));
        assert_eq!(tasks.snapshot(third), Ok(third_before));
    }

    #[test]
    fn direct_wake_requires_exact_admitted_blocked_target() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let supervisor = create_task(&mut circles, &mut tasks, 1);
        let vessel = create_task(&mut circles, &mut tasks, 2);
        let unadmitted = create_task(&mut circles, &mut tasks, 3);
        let mut scheduler = scheduler_table::new(3).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, supervisor)
            .expect("admit supervisor");
        scheduler.start_next(&mut tasks).expect("start supervisor");
        scheduler
            .park_current(&mut tasks, supervisor)
            .expect("park supervisor");
        scheduler
            .admit(&mut circles, &mut tasks, vessel)
            .expect("admit vessel");
        scheduler.start_next(&mut tasks).expect("start vessel");
        let before = scheduler.clone();
        let supervisor_before = tasks.snapshot(supervisor).expect("supervisor");
        let vessel_before = tasks.snapshot(vessel).expect("vessel");

        assert_eq!(
            scheduler.fault_current_and_wake(&mut tasks, supervisor, vessel),
            Err(scheduler_error::wrong_current_task)
        );
        assert_eq!(
            scheduler.fault_current_and_wake(&mut tasks, vessel, vessel),
            Err(scheduler_error::task(task_error::same_task))
        );
        assert_eq!(
            scheduler.fault_current_and_wake(&mut tasks, vessel, unadmitted),
            Err(scheduler_error::task_not_admitted)
        );
        assert_eq!(
            scheduler.complete_current_and_wake(&mut tasks, vessel, unadmitted),
            Err(scheduler_error::task_not_admitted)
        );
        assert_eq!(scheduler, before);
        assert_eq!(tasks.snapshot(supervisor), Ok(supervisor_before));
        assert_eq!(tasks.snapshot(vessel), Ok(vessel_before));

        let mut malformed = scheduler.clone();
        let supervisor_slot = malformed
            .record_index(supervisor)
            .expect("supervisor record");
        malformed.records[supervisor_slot].context = initial_context;
        assert_eq!(
            malformed.validate(&tasks),
            Err(scheduler_error::corrupt_state)
        );
    }

    #[test]
    fn blocked_dispatch_sequence_exhaustion_is_failure_atomic() {
        let (mut circles, mut tasks, first, second) = two_tasks();
        let mut scheduler = scheduler_table::new(2).expect("scheduler");
        scheduler
            .admit(&mut circles, &mut tasks, first)
            .expect("admit first");
        scheduler
            .admit(&mut circles, &mut tasks, second)
            .expect("admit second");
        scheduler.start_next(&mut tasks).expect("start first");
        scheduler.next_dispatch_sequence = u64::MAX;

        let last = scheduler
            .block_current_and_dispatch(&mut tasks, first, second)
            .expect("last block dispatch");
        assert_eq!(last.dispatch().sequence(), u64::MAX);
        assert_eq!(
            scheduler
                .snapshot(&tasks)
                .expect("exhausted snapshot")
                .next_dispatch_sequence(),
            None
        );
        let before = scheduler.clone();
        let first_before = tasks.snapshot(first).expect("blocked first");
        let second_before = tasks.snapshot(second).expect("running second");

        assert_eq!(
            scheduler.complete_current_and_wake(&mut tasks, second, first),
            Err(scheduler_error::dispatch_sequence_exhausted)
        );
        assert_eq!(
            scheduler.fault_current_and_wake(&mut tasks, second, first),
            Err(scheduler_error::dispatch_sequence_exhausted)
        );
        assert_eq!(scheduler, before);
        assert_eq!(tasks.snapshot(first), Ok(first_before));
        assert_eq!(tasks.snapshot(second), Ok(second_before));

        let mut malformed = scheduler.clone();
        malformed.queue[malformed.queue_head] = Some(first);
        malformed.queue_depth = 1;
        assert_eq!(
            malformed.validate(&tasks),
            Err(scheduler_error::corrupt_state)
        );
    }
}
