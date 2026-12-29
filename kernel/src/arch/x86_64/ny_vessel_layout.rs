//! A boot profile fixes the user addresses before the application arrives.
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
    pub(super) fn receive(
        read: impl FnOnce(&mut [u8]) -> Result<(), &'static str>,
    ) -> Result<Self, &'static str> {
        let mut frame = [0; 5];
        read(&mut frame)?;
        match &frame {
            b"NYS1\x01" => Ok(Self::standard),
            b"NYS1\x02" => Ok(Self::filter),
            _ => Err("ny_plan_selection_invalid"),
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

#[cfg(test)]
mod tests {
    use super::layout;

    #[test]
    fn selection_consumes_only_the_versioned_profile_record() {
        for id in 0..=u8::MAX {
            let mut input = *b"NYS1\0NYI1";
            input[4] = id;
            let mut remaining = &input[..];
            let selected = layout::receive(|frame| {
                frame.copy_from_slice(&remaining[..frame.len()]);
                remaining = &remaining[frame.len()..];
                Ok(())
            });
            assert_eq!(remaining, b"NYI1");
            match id {
                1 => assert_eq!(selected, Ok(layout::standard)),
                2 => assert_eq!(selected, Ok(layout::filter)),
                _ => assert_eq!(selected, Err("ny_plan_selection_invalid")),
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
    fn selection_has_no_default_on_partial_or_unknown_frames() {
        for invalid in [b"NYS0\x01", b"NYS2\x02", b"NYI1\x01", b"nys1\x02"] {
            assert_eq!(
                layout::receive(|frame| {
                    frame.copy_from_slice(invalid);
                    Ok(())
                }),
                Err("ny_plan_selection_invalid")
            );
        }
        for end in 0..5 {
            assert_eq!(
                layout::receive(|frame| {
                    frame[..end].copy_from_slice(&b"NYS1\x02"[..end]);
                    Err("ny_plan_selection_failed")
                }),
                Err("ny_plan_selection_failed")
            );
        }
    }
}
