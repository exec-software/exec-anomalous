#![forbid(unsafe_code)]

//! One signal stack per suspended thread in the pinned linker test. The
//! live binding owns a range, never a pointer back into the caller's frame.
use crate::arch::x86_64::linux_loader_reply::{follows_mapping, stack_output_at_offset};
use crate::identity::task_identity;

pub(super) const width: usize = 24;

pub(super) fn source([start, end]: [u64; 2], rsp: u64, address: u64) -> bool {
    address.is_multiple_of(8)
        && end.checked_sub(start).is_some_and(|bytes| {
            stack_output_at_offset(start, bytes, rsp, address, width as u64, 8)
        })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct owner {
    pub(super) caller: task_identity,
    pub(super) veil: task_identity,
    pub(super) incarnation: u64,
    pub(super) root: u64,
    pub(super) fs: u64,
    pub(super) span: [u64; 2],
}

impl owner {
    // The observer interprets stack_t. Independently require the bytes it
    // received to describe the complete already-guarded span. No address in
    // the caller's input supplies the destination of a kernel access.
    fn matches(self, bytes: &[u8; width]) -> bool {
        let [base, length] = self.span;
        base != 0
            && length != 0
            && base.checked_add(length).is_some()
            && bytes[..8] == base.to_le_bytes()
            && bytes[8..12] == [0; 4]
            // Bytes 12..16 are ABI padding.
            && bytes[16..] == length.to_le_bytes()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum registration {
    #[default]
    empty,
    delivered(owner, [u64; 4]),
    refused(owner, [u64; 4]),
    active(owner, [u64; 4]),
    retired([u64; 2]),
}

impl registration {
    pub(super) fn deliver(
        &self,
        thread: owner,
        guard: [u64; 4],
        ticket: [u64; 4],
        bytes: &[u8; width],
    ) -> Option<Self> {
        (*self == Self::empty && follows_mapping(guard, ticket, 1) && thread.matches(bytes))
            .then_some(Self::delivered(thread, ticket))
    }

    pub(super) fn refuse(&self, thread: owner, ticket: [u64; 4], result: u64) -> Option<Self> {
        (*self == Self::delivered(thread, ticket) && result == 1)
            .then_some(Self::refused(thread, ticket))
    }

    pub(super) fn prepare(
        &self,
        thread: owner,
        ticket: [u64; 4],
        fresh: &[u8; width],
        result: u64,
    ) -> Option<Self> {
        (*self == Self::refused(thread, ticket) && result == 0 && thread.matches(fresh))
            .then_some(Self::active(thread, ticket))
    }

    pub(super) fn advance(&self, thread: owner, ticket: [u64; 4], named: [u64; 2]) -> Option<Self> {
        let Self::active(original, previous) = *self else {
            return None;
        };
        (thread == original && follows_mapping(previous, ticket, 1) && named == original.span)
            .then_some(Self::active(original, ticket))
    }

    pub(super) fn retire(&self, thread: owner, ticket: [u64; 4], named: [u64; 2]) -> Option<Self> {
        self.advance(thread, ticket, named)?;
        Some(Self::retired(thread.span))
    }
}

#[cfg(test)]
#[path = "android_altstack_tests.rs"]
mod tests;
