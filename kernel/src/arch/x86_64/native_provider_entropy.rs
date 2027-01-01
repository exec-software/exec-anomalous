//! One boot-local incarnation draw. The trusted supervisor looks up the
//! current live task before calling this grant and owns the exact output buffer.

use crate::identity::task_identity;

use super::bounded_rdrand;

pub(super) const draw_bytes: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum error {
    stale_owner,
    spent,
    source_unavailable,
}

pub(super) struct entropy_grant {
    owner: task_identity,
    spent: bool,
}

impl entropy_grant {
    /// The supervisor supplies an independently admitted task incarnation.
    pub(super) const fn new(owner: task_identity) -> Self {
        Self {
            owner,
            spent: false,
        }
    }

    /// The supervisor resolves `current` through a fresh live identity lookup.
    #[cfg(not(test))]
    pub(super) fn fill_once(
        &mut self,
        current: task_identity,
        output: &mut [u8; draw_bytes],
    ) -> Result<(), error> {
        self.fill_once_with(current, output, bounded_rdrand::acquire)
    }

    fn fill_once_with(
        &mut self,
        current: task_identity,
        output: &mut [u8; draw_bytes],
        acquire: impl FnOnce(&mut [u8; draw_bytes]) -> bool,
    ) -> Result<(), error> {
        if current != self.owner {
            return Err(error::stale_owner);
        }
        if self.spent {
            return Err(error::spent);
        }

        self.spent = true;
        let mut staged = [0; draw_bytes];
        let acquired = acquire(&mut staged);
        if acquired {
            output.copy_from_slice(&staged);
        }
        bounded_rdrand::erase(&mut staged);
        if !acquired {
            return Err(error::source_unavailable);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{circle_id, task_id};

    fn identity(task_slot: usize, task_generation: u64, circle_generation: u64) -> task_identity {
        task_identity::new(
            task_id::try_from_parts(task_slot, task_generation).unwrap(),
            circle_id::try_from_parts(7, circle_generation).unwrap(),
        )
    }

    #[test]
    fn only_the_exact_live_owner_can_spend_the_grant() {
        let owner = identity(3, 11, 5);
        let mut grant = entropy_grant::new(owner);
        let mut output = [0xa5; draw_bytes];

        for other in [identity(4, 11, 5), identity(3, 12, 5), identity(3, 11, 6)] {
            assert_eq!(
                grant.fill_once_with(other, &mut output, |_| panic!("wrong owner drew bytes")),
                Err(error::stale_owner)
            );
            assert_eq!(output, [0xa5; draw_bytes]);
        }

        let expected = core::array::from_fn(|index| index as u8);
        assert_eq!(
            grant.fill_once_with(owner, &mut output, |staged| {
                staged.copy_from_slice(&expected);
                true
            }),
            Ok(())
        );
        assert_eq!(output, expected);
        assert_eq!(
            grant.fill_once_with(owner, &mut output, |_| panic!("spent grant drew bytes")),
            Err(error::spent)
        );
        assert_eq!(output, expected);
    }

    #[test]
    fn an_incomplete_source_spends_the_grant_without_publishing_bytes() {
        let owner = identity(3, 11, 5);
        let mut grant = entropy_grant::new(owner);
        let mut output = [0xa5; draw_bytes];

        assert_eq!(
            grant.fill_once_with(owner, &mut output, |staged| {
                staged[..8].fill(0x79);
                false
            }),
            Err(error::source_unavailable)
        );
        assert_eq!(output, [0xa5; draw_bytes]);
        assert_eq!(
            grant.fill_once_with(owner, &mut output, |_| panic!("failed grant drew again")),
            Err(error::spent)
        );
        assert_eq!(output, [0xa5; draw_bytes]);
    }
}
