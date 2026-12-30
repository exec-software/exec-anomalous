//! Handing an arriving frame to whoever asked for that protocol.
//!
//! Every receive in this kernel so far is a loop that waits for one specific
//! answer and stops: wait for an ARP reply, wait for a datagram on port 68.
//! That works when the kernel knows what it is waiting for, and it is the
//! wrong shape for everything else -- two things cannot wait at once, and
//! nothing can arrive that was not asked for.
//!
//! So: a frame arrives, and whoever registered for what it carries is handed
//! it.
//!
//! # A handler must not be called while the device is borrowed
//!
//! The hazard this is built around, and the reason it is written as a table
//! and a `deliver` rather than as a loop inside the receive path. The obvious
//! shape -- read a frame and call its handler without letting go -- gives
//! every handler a device it cannot borrow, because the caller is still
//! holding it. A handler that wants to answer a question would be refused
//! `busy` by its own dispatcher.
//!
//! The frame is already copied out of the device's buffer by `receive`, so
//! there is nothing to hold on to: **read under the borrow, dispatch outside
//! it**. The same answer as
//! [`send_to_neighbour`](super::send_to_neighbour)'s, for the same reason.
//!
//! # Nothing is dropped quietly
//!
//! A frame carrying something nobody registered for is counted and reported.
//! It is not an error -- a segment carries plenty this kernel has no business
//! with -- but a count that only ever goes up is how anyone finds out that a
//! protocol was expected and never wired.

use super::ethernet_arrival::{arrival, read};

/// How many protocols can be registered for.
///
/// Four: ARP and IPv4 are the two that exist, and a table with no room to
/// spare would make the full case unreachable and therefore untested.
pub(super) const registrations: usize = 4;

/// What a handler is.
///
/// A plain function pointer, not a closure: there is no allocator to box one
/// in, and a closure that captures nothing is a function anyway. It is handed
/// what was read of the frame and the frame itself, so that a handler which
/// wants the body does not read the header a second time.
pub(super) type handler = fn(&arrival, &[u8]);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum registration_error {
    /// Every slot is taken.
    table_full,
    /// Something already handles that protocol. Refused rather than replaced
    /// or added alongside: two handlers for one protocol is a question about
    /// which runs, and silently answering it either way is worse than saying
    /// the registration is ambiguous.
    already_handled,
}

pub(super) const fn registration_named(error: registration_error) -> &'static str {
    match error {
        registration_error::table_full => "table_full",
        registration_error::already_handled => "already_handled",
    }
}

/// What became of one frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum delivery {
    /// Handed to a handler.
    delivered(u16),
    /// Read, and nobody wanted it.
    unclaimed(u16),
    /// Not a frame this kernel could read at all.
    unreadable,
    /// Addressed to some other host. Separate from `unclaimed` because the
    /// two mean different things to whoever is reading the counts: one is a
    /// protocol nobody wired, the other is a frame that should not have been
    /// given to this kernel in the first place.
    not_for_us,
}

/// Who handles what.
pub(super) struct deliveries {
    entries: [Option<(u16, handler)>; registrations],
    delivered: u32,
    unclaimed: u32,
    not_for_us: u32,
    unreadable: u32,
}

impl deliveries {
    pub(super) const fn new() -> Self {
        Self {
            entries: [None; registrations],
            delivered: 0,
            unclaimed: 0,
            not_for_us: 0,
            unreadable: 0,
        }
    }

    pub(super) fn register(
        &mut self,
        protocol: u16,
        to: handler,
    ) -> Result<(), registration_error> {
        if self.handler_for(protocol).is_some() {
            return Err(registration_error::already_handled);
        }
        let Some(slot) = self.entries.iter().position(|entry| entry.is_none()) else {
            return Err(registration_error::table_full);
        };
        self.entries[slot] = Some((protocol, to));
        Ok(())
    }

    /// Hand one frame to whoever wants it.
    ///
    /// Takes the frame by reference and nothing else: no device, no table, no
    /// borrow of anything. That is what makes it safe to call from outside the
    /// device borrow, which is the only place it may be called from.
    pub(super) fn deliver(&mut self, frame: &[u8], mac: [u8; 6]) -> delivery {
        let Ok(seen) = read(frame, mac) else {
            self.unreadable = self.unreadable.saturating_add(1);
            return delivery::unreadable;
        };
        // A frame for somebody else is counted and not handed on. A handler
        // registered for IPv4 has no way to tell that the frame it was given
        // was addressed elsewhere, so it must not be given one.
        if !matches!(
            seen.to,
            super::ethernet_arrival::addressed::to_us
                | super::ethernet_arrival::addressed::broadcast
        ) {
            self.not_for_us = self.not_for_us.saturating_add(1);
            return delivery::not_for_us;
        }
        let Some(to) = self.handler_for(seen.carrying) else {
            self.unclaimed = self.unclaimed.saturating_add(1);
            return delivery::unclaimed(seen.carrying);
        };
        self.delivered = self.delivered.saturating_add(1);
        to(&seen, frame);
        delivery::delivered(seen.carrying)
    }

    pub(super) fn delivered(&self) -> u32 {
        self.delivered
    }

    pub(super) fn unclaimed(&self) -> u32 {
        self.unclaimed
    }

    pub(super) fn not_for_us(&self) -> u32 {
        self.not_for_us
    }

    pub(super) fn unreadable(&self) -> u32 {
        self.unreadable
    }

    pub(super) fn registered(&self) -> usize {
        self.entries.iter().filter(|entry| entry.is_some()).count()
    }

    fn handler_for(&self, protocol: u16) -> Option<handler> {
        self.entries
            .iter()
            .flatten()
            .find(|(held, _)| *held == protocol)
            .map(|(_, to)| *to)
    }
}

#[cfg(test)]
mod tests {
    use super::super::ethernet_arrival::{address_resolution, internet};
    use super::*;
    use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

    const us: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const them: [u8; 6] = [0x52, 0x55, 0x0a, 0x00, 0x02, 0x02];

    /// A handler needs a counter, and a counter has to be static because a
    /// handler is a plain function with nothing captured. Statics are shared
    /// by every test in the binary and the tests run at once, so each test
    /// gets **its own** pair -- the first draft shared them and two tests
    /// failed on each other's work, which is the hazard this comment exists
    /// to stop someone re-introducing.
    macro_rules! tally {
        ($counter:ident, $name:ident) => {
            static $counter: AtomicU32 = AtomicU32::new(0);
            fn $name(_: &arrival, _: &[u8]) {
                $counter.fetch_add(1, Ordering::Relaxed);
            }
        };
    }

    tally!(matched_right, count_right);
    tally!(matched_wrong, count_wrong);
    tally!(unclaimed_calls, count_unclaimed);
    tally!(elsewhere_calls, count_elsewhere);
    tally!(broadcast_calls, count_broadcast);
    tally!(duplicate_calls, count_duplicate);
    tally!(full_calls, count_full);
    tally!(rising_calls, count_rising);

    static body_seen: AtomicUsize = AtomicUsize::new(0);
    static first_body_byte: AtomicU32 = AtomicU32::new(0);

    fn count_resolution(seen: &arrival, frame: &[u8]) {
        matched_right.fetch_add(1, Ordering::Relaxed);
        body_seen.store(seen.body_bytes, Ordering::Relaxed);
        first_body_byte.store(u32::from(frame[seen.body_at]), Ordering::Relaxed);
    }

    fn frame(to: [u8; 6], carrying: u16, body: &[u8]) -> [u8; 64] {
        let mut out = [0u8; 64];
        out[..6].copy_from_slice(&to);
        out[6..12].copy_from_slice(&them);
        out[12..14].copy_from_slice(&carrying.to_be_bytes());
        out[14..14 + body.len()].copy_from_slice(body);
        out
    }

    #[test]
    fn a_frame_goes_to_whoever_registered_for_what_it_carries() {
        let mut table = deliveries::new();
        assert_eq!(table.registered(), 0);
        table
            .register(address_resolution, count_resolution)
            .unwrap();
        table.register(internet, count_wrong).unwrap();
        assert_eq!(table.registered(), 2);

        let bytes = frame(us, address_resolution, &[0xab, 2, 3]);
        assert_eq!(
            table.deliver(&bytes, us),
            delivery::delivered(address_resolution)
        );
        assert_eq!(matched_right.load(Ordering::Relaxed), 1);
        assert_eq!(
            matched_wrong.load(Ordering::Relaxed),
            0,
            "the handler for the other protocol was called"
        );
        // The body the frame carried, so a handler need not read the header
        // a second time to find it.
        assert_eq!(body_seen.load(Ordering::Relaxed), 50);
        assert_eq!(first_body_byte.load(Ordering::Relaxed), 0xab);

        // And the other one, so that "the right handler" is a claim about
        // matching rather than about there being only one.
        let other = frame(us, internet, &[1]);
        assert_eq!(table.deliver(&other, us), delivery::delivered(internet));
        assert_eq!(matched_wrong.load(Ordering::Relaxed), 1);
        assert_eq!(
            matched_right.load(Ordering::Relaxed),
            1,
            "the first handler was called a second time"
        );
        assert_eq!(table.delivered(), 2);
    }

    #[test]
    fn a_protocol_nobody_registered_for_is_counted_and_not_delivered() {
        let mut table = deliveries::new();
        table.register(internet, count_unclaimed).unwrap();
        let bytes = frame(us, 0x86dd, &[]);
        assert_eq!(table.deliver(&bytes, us), delivery::unclaimed(0x86dd));
        assert_eq!(table.unclaimed(), 1);
        assert_eq!(table.delivered(), 0);
        assert_eq!(unclaimed_calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_frame_for_another_host_never_reaches_a_handler() {
        // A handler registered for IPv4 has no way to tell that the frame it
        // was given was addressed elsewhere, so it must not be given one.
        let mut table = deliveries::new();
        table.register(internet, count_elsewhere).unwrap();
        let bytes = frame(them, internet, &[]);
        assert_eq!(table.deliver(&bytes, us), delivery::not_for_us);
        assert_eq!(table.not_for_us(), 1);
        assert_eq!(table.delivered(), 0);
        assert_eq!(elsewhere_calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_broadcast_is_delivered_because_it_is_for_everyone() {
        let mut table = deliveries::new();
        table.register(internet, count_broadcast).unwrap();
        let bytes = frame([0xff; 6], internet, &[]);
        assert_eq!(table.deliver(&bytes, us), delivery::delivered(internet));
        assert_eq!(broadcast_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn something_that_is_not_a_frame_is_counted_apart() {
        let mut table = deliveries::new();
        let bytes = frame(us, internet, &[]);
        assert_eq!(table.deliver(&bytes[..6], us), delivery::unreadable);
        assert_eq!(table.unreadable(), 1);
        assert_eq!(
            table.unclaimed(),
            0,
            "told apart from a protocol nobody wanted"
        );
    }

    #[test]
    fn two_handlers_for_one_protocol_are_refused_rather_than_ordered() {
        let mut table = deliveries::new();
        table.register(internet, count_duplicate).unwrap();
        assert_eq!(
            table.register(internet, count_wrong),
            Err(registration_error::already_handled)
        );
        assert_eq!(table.registered(), 1, "and the first is still the one");
        table.deliver(&frame(us, internet, &[]), us);
        assert_eq!(duplicate_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_full_table_refuses_rather_than_replacing() {
        let mut table = deliveries::new();
        for protocol in 0..registrations as u16 {
            table.register(protocol, count_full).expect("a slot");
        }
        assert_eq!(table.registered(), registrations);
        assert_eq!(
            table.register(0x0800, count_full),
            Err(registration_error::table_full)
        );
        // And every earlier registration survived: a table that replaced one
        // to make room would accept each of these.
        for protocol in 0..registrations as u16 {
            assert_eq!(
                table.register(protocol, count_full),
                Err(registration_error::already_handled),
                "protocol {protocol} was replaced"
            );
        }
    }

    #[test]
    fn the_counts_begin_at_nothing_and_rise_only_where_they_should() {
        let mut table = deliveries::new();
        assert_eq!(
            (
                table.delivered(),
                table.unclaimed(),
                table.not_for_us(),
                table.unreadable()
            ),
            (0, 0, 0, 0)
        );
        table.register(internet, count_rising).unwrap();
        for _ in 0..3 {
            table.deliver(&frame(us, 0x86dd, &[]), us);
        }
        assert_eq!(table.unclaimed(), 3);
        assert_eq!(table.delivered(), 0);
        assert_eq!(rising_calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn every_refusal_is_named_distinctly() {
        assert_ne!(
            registration_named(registration_error::table_full),
            registration_named(registration_error::already_handled)
        );
        assert!(!registration_named(registration_error::table_full).is_empty());
        assert!(!registration_named(registration_error::already_handled).is_empty());
    }
}
