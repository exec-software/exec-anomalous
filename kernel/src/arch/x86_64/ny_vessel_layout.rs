//! A launch profile fixes the user addresses before the application arrives.
//! Neither a Windows image nor the Ny offer can change the layout.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum layout {
    standard,
    filter,
}

impl layout {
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
}

#[cfg(any(test, feature = "ny_selectable_peer_test"))]
#[derive(Debug, Eq, PartialEq)]
pub(super) struct request {
    pub(super) profile: layout,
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
            (Self::first, b"NYS1") | (Self::next | Self::retry, b"NYN1") => session::single,
            (Self::first, b"NYP1") => session::pair,
            (Self::first, b"NYR1") => session::recover,
            (Self::first, b"NYF1") if frame[4] == 2 => session::failover,
            (Self::first, b"NYL1") if frame[4] == 2 => session::stream,
            _ => return Err("ny_plan_selection_invalid"),
        };
        let profile = match frame[4] {
            1 => layout::standard,
            2 => layout::filter,
            _ => return Err("ny_plan_selection_invalid"),
        };
        Ok(request { profile, mode })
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
            (selection::first, b"NYR1", session::recover),
            (selection::first, b"NYF1", session::failover),
            (selection::first, b"NYL1", session::stream),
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
                    1 if !matches!(mode, session::failover | session::stream) => Ok(request {
                        profile: layout::standard,
                        mode,
                    }),
                    2 => Ok(request {
                        profile: layout::filter,
                        mode,
                    }),
                    _ => Err("ny_plan_selection_invalid"),
                };
                assert_eq!(selected, expected);
            }
        }
        assert_eq!(
            (layout::standard.label(), layout::standard.writable_pages()),
            ("getkey", 3)
        );
        assert_eq!(
            (layout::filter.label(), layout::filter.writable_pages()),
            ("rot13", 4)
        );
    }

    #[test]
    fn selection_has_no_default_on_partial_or_out_of_order_frames() {
        for phase in [selection::first, selection::next, selection::retry] {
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
            ] {
                rejected(invalid);
            }
            let valid = match phase {
                selection::first => {
                    rejected(b"NYN1\x01");
                    b"NYP1\x01"
                }
                selection::next | selection::retry => {
                    rejected(b"NYR1\x01");
                    rejected(b"NYF1\x02");
                    rejected(b"NYL1\x02");
                    rejected(b"NYP1\x01");
                    rejected(b"NYS1\x02");
                    b"NYN1\x02"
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
