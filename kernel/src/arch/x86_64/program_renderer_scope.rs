//! Shared renderer gate authorization before any state or reply transfer.

use crate::identity::task_identity;
use anomalous_native_runtime::program_status;

pub(super) fn authorize(
    owner: task_identity,
    active: task_identity,
    handle: Option<u64>,
    requested: u64,
    granted: u64,
    required: u64,
    reserved: u64,
) -> Result<(), u64> {
    let handle = handle.ok_or(program_status::closed)?;
    if owner != active || handle != requested || granted & required == 0 {
        return Err(program_status::denied);
    }
    if reserved != 0 {
        return Err(program_status::invalid);
    }
    Ok(())
}

#[cfg(all(test, feature = "native_renderer_desktop_test"))]
mod tests {
    use super::*;
    use crate::identity::{circle_id, task_id};
    use anomalous_native_runtime::service;

    #[test]
    fn desktop_snapshot_grant_is_disjoint_and_revocable() {
        check_snapshot_grant(service::desktop_bridge, service::desktop_state_read);
    }

    #[cfg(feature = "native_renderer_sidebar_test")]
    #[test]
    fn sidebar_snapshot_grant_is_disjoint_and_revocable() {
        check_snapshot_grant(service::sidebar_bridge, service::sidebar_state_read);
    }

    #[cfg(feature = "native_renderer_conversation_test")]
    #[test]
    fn conversation_snapshot_grant_is_disjoint_and_revocable() {
        check_snapshot_grant(
            service::conversation_bridge,
            service::conversation_state_read,
        );
    }

    #[cfg(feature = "native_renderer_persistence_test")]
    #[test]
    fn conversation_proposal_is_a_separate_revocable_grant() {
        check_snapshot_grant(
            service::conversation_update | service::renderer_reply_write,
            service::conversation_update,
        );
    }

    fn check_snapshot_grant(grant: u64, read: u64) {
        let circle = circle_id::try_from_parts(0, 1).unwrap();
        let owner = task_identity::new(task_id::try_from_parts(0, 1).unwrap(), circle);
        let later = task_identity::new(task_id::try_from_parts(0, 2).unwrap(), circle);
        let handle = Some(0x83);
        let check = |active, requested, granted, required, reserved| {
            authorize(
                owner, active, handle, requested, granted, required, reserved,
            )
        };
        assert_eq!(check(owner, 0x83, grant, read, 0), Ok(()));
        for other_read in [
            service::appearance_state_read,
            service::setup_state_read,
            service::desktop_state_read,
            #[cfg(feature = "native_renderer_sidebar_test")]
            service::sidebar_state_read,
            #[cfg(feature = "native_renderer_conversation_test")]
            service::conversation_state_read,
            #[cfg(feature = "native_renderer_persistence_test")]
            service::conversation_update,
        ] {
            if other_read == read {
                continue;
            }
            assert_eq!(
                check(owner, 0x83, grant, other_read, 0),
                Err(program_status::denied)
            );
        }
        for other_grant in [
            service::setup_bridge,
            service::appearance_bridge,
            service::renderer_reply_write,
            service::desktop_bridge,
            #[cfg(feature = "native_renderer_sidebar_test")]
            service::sidebar_bridge,
            #[cfg(feature = "native_renderer_conversation_test")]
            service::conversation_bridge,
        ] {
            if other_grant == grant {
                continue;
            }
            assert_eq!(
                check(owner, 0x83, other_grant, read, 0),
                Err(program_status::denied)
            );
        }
        assert_eq!(
            check(later, 0x83, grant, read, 0),
            Err(program_status::denied)
        );
        assert_eq!(
            check(owner, 0x84, grant, read, 0),
            Err(program_status::denied)
        );
        assert_eq!(
            check(owner, 0x83, grant, read, 1),
            Err(program_status::invalid)
        );
        assert_eq!(
            authorize(owner, owner, None, 0x83, 0, read, 0),
            Err(program_status::closed)
        );
    }
}
