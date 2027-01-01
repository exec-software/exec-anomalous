//! A launch profile fixes the user addresses before the application arrives.
//! Neither a Windows image nor the Ny offer can change them.
//!
//! The profile is named apart from `ny_vessel_layout`, which settles a console
//! vessel's extents from its header magic. Both arrived calling themselves the
//! layout, and they answer different questions: this one is chosen before the
//! image is seen, that one is read out of the image. `profile::standard` and
//! `vessel_layout::compact` do describe the same map, which is a convergence
//! worth collapsing once both features are on one branch; this merge keeps
//! them apart so that it changes neither feature's behaviour.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum profile {
    standard,
    filter,
}

impl profile {
    // The filter's zero-fill starts partway into the state page. Its last
    // partial page would overlap the standard mailbox.
    pub(super) const fn writable_pages(self) -> u64 {
        match self {
            Self::standard => 3,
            Self::filter => 4,
        }
    }

    #[cfg(any(test, feature = "ny_selectable_peer_test"))]
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::standard => "getkey",
            Self::filter => "rot13",
        }
    }
}

#[cfg(any(test, feature = "ny_selectable_peer_test"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum selection {
    first,
    next,
    after_stream,
    retry,
}

#[cfg(any(test, feature = "ny_selectable_peer_test"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum session {
    single,
    pair,
    recover,
    failover,
    stream,
    stream_relaunch,
}

#[cfg(any(test, feature = "ny_selectable_peer_test"))]
impl session {
    /// A paired opening determines the first run and which choices may
    /// follow its release. The second frame always specifies a final run.
    pub(super) const fn first_of_pair(self) -> Option<(Self, selection)> {
        match self {
            Self::pair | Self::failover => Some((self, selection::next)),
            Self::stream_relaunch => Some((Self::stream, selection::after_stream)),
            Self::single | Self::recover | Self::stream => None,
        }
    }
}

#[cfg(any(test, feature = "ny_selectable_peer_test"))]
#[derive(Debug, Eq, PartialEq)]
pub(super) struct request {
    pub(super) profile: profile,
    pub(super) mode: session,
}

#[cfg(any(test, feature = "ny_selectable_peer_test"))]
impl selection {
    // Only the opening request can ask for another launch. Reading five
    // bytes never consumes part of the subsequent image envelope.
    pub(super) fn receive(
        self,
        read: impl FnOnce(&mut [u8]) -> Result<(), &'static str>,
    ) -> Result<request, &'static str> {
        let mut frame = [0; 5];
        read(&mut frame)?;
        let mode = match (self, &frame[..4]) {
            (Self::first, b"NYS1") | (Self::next | Self::after_stream | Self::retry, b"NYN1") => {
                session::single
            }
            (Self::after_stream, b"NYU1") if frame[4] == 2 => session::stream,
            (Self::first, b"NYP1") => session::pair,
            (Self::first, b"NYR1") => session::recover,
            (Self::first, b"NYF1") if frame[4] == 2 => session::failover,
            (Self::first, b"NYL1") if frame[4] == 2 => session::stream,
            (Self::first, b"NYT1") if frame[4] == 2 => session::stream_relaunch,
            _ => return Err("ny_plan_selection_invalid"),
        };
        let selected = match frame[4] {
            1 => profile::standard,
            2 => profile::filter,
            _ => return Err("ny_plan_selection_invalid"),
        };
        Ok(request {
            profile: selected,
            mode,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_consumes_only_the_versioned_profile_record() {
        for (phase, tag, mode) in [
            (selection::first, b"NYS1", session::single),
            (selection::first, b"NYP1", session::pair),
            (selection::next, b"NYN1", session::single),
            (selection::after_stream, b"NYN1", session::single),
            (selection::after_stream, b"NYU1", session::stream),
            (selection::first, b"NYR1", session::recover),
            (selection::first, b"NYF1", session::failover),
            (selection::first, b"NYL1", session::stream),
            (selection::first, b"NYT1", session::stream_relaunch),
            (selection::retry, b"NYN1", session::single),
        ] {
            for id in 0..=u8::MAX {
                let mut input = *b"NYS1\0NYI1";
                input[..4].copy_from_slice(tag);
                input[4] = id;
                let mut remaining = &input[..];
                let selected = phase.receive(|frame| {
                    frame.copy_from_slice(&remaining[..frame.len()]);
                    remaining = &remaining[frame.len()..];
                    Ok(())
                });
                assert_eq!(remaining, b"NYI1");
                let expected = match id {
                    1 if matches!(mode, session::single | session::pair | session::recover) => {
                        Ok(request {
                            profile: profile::standard,
                            mode,
                        })
                    }
                    2 => Ok(request {
                        profile: profile::filter,
                        mode,
                    }),
                    _ => Err("ny_plan_selection_invalid"),
                };
                assert_eq!(selected, expected);
            }
        }
        assert_eq!(
            (
                profile::standard.label(),
                profile::standard.writable_pages()
            ),
            ("getkey", 3)
        );
        assert_eq!(
            (profile::filter.label(), profile::filter.writable_pages()),
            ("rot13", 4)
        );
    }

    #[test]
    fn only_stream_relaunch_permits_a_second_independent_stream() {
        use session::*;
        for mode in [single, recover, stream] {
            assert_eq!(mode.first_of_pair(), None);
        }
        for mode in [pair, failover] {
            assert_eq!(mode.first_of_pair(), Some((mode, selection::next)));
        }
        assert_eq!(
            stream_relaunch.first_of_pair(),
            Some((stream, selection::after_stream))
        );
    }

    #[test]
    fn selection_has_no_default_on_partial_or_out_of_order_frames() {
        for phase in [
            selection::first,
            selection::next,
            selection::after_stream,
            selection::retry,
        ] {
            let rejected = |bytes: &[u8; 5]| {
                assert_eq!(
                    phase.receive(|frame| {
                        frame.copy_from_slice(bytes);
                        Ok(())
                    }),
                    Err("ny_plan_selection_invalid")
                );
            };
            for invalid in [
                b"NYS0\x01",
                b"NYS2\x02",
                b"NYI1\x01",
                b"nys1\x02",
                b"NYP2\x01",
                b"NYN2\x02",
                b"NYR2\x01",
                b"NYF2\x02",
                b"NYL2\x02",
                b"NYT2\x02",
                b"NYU2\x02",
            ] {
                rejected(invalid);
            }
            if phase != selection::after_stream {
                rejected(b"NYU1\x02");
            }
            let valid = match phase {
                selection::first => {
                    rejected(b"NYN1\x01");
                    b"NYP1\x01"
                }
                selection::next | selection::after_stream | selection::retry => {
                    rejected(b"NYR1\x01");
                    rejected(b"NYF1\x02");
                    rejected(b"NYL1\x02");
                    rejected(b"NYT1\x02");
                    rejected(b"NYP1\x01");
                    rejected(b"NYS1\x02");
                    if phase == selection::after_stream {
                        b"NYU1\x02"
                    } else {
                        b"NYN1\x02"
                    }
                }
            };
            for end in 0..5 {
                assert_eq!(
                    phase.receive(|frame| {
                        frame[..end].copy_from_slice(&valid[..end]);
                        Err("ny_plan_selection_failed")
                    }),
                    Err("ny_plan_selection_failed")
                );
            }
        }
    }
}
