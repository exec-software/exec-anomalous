//! Private arena storage used only by the typed setup vessel. The release
//! qualification measures construction on the separate guarded setup stack.

use anomalous_program_executor::flow::execution_workspace;
use anomalous_program_flow::validation_workspace;
use core::mem::{align_of, needs_drop, size_of};

pub(super) const alignment: usize = align_of::<validation_workspace<'static>>();
const validation_bytes: usize = size_of::<validation_workspace<'static>>();
const execution_bytes: usize = size_of::<execution_workspace<'static>>();

pub(super) struct arenas<'a> {
    pub(super) workspaces: &'a mut [u8],
    #[cfg(feature = "native_setup_bridge")]
    pub(super) state: super::native_setup_bridge::transport<'a>,
    #[cfg(all(
        feature = "native_setup_completion",
        not(feature = "native_setup_bridge")
    ))]
    pub(super) state: super::native_setup_completion::transport<'a>,
    #[cfg(all(
        feature = "native_setup_state",
        not(any(feature = "native_setup_completion", feature = "native_setup_bridge"))
    ))]
    pub(super) state: super::native_setup_state::transport<'a>,
}

const _: () = {
    assert!(alignment == align_of::<execution_workspace<'static>>());
    assert!(validation_bytes.is_multiple_of(alignment));
    assert!(!needs_drop::<validation_workspace<'static>>());
    assert!(!needs_drop::<execution_workspace<'static>>());
};

pub(super) fn split(storage: &mut [u8]) -> (&mut [u8], &mut [u8]) {
    assert!(storage.len() >= validation_bytes + execution_bytes);
    let (validation, execution) = storage.split_at_mut(validation_bytes);
    (validation, &mut execution[..execution_bytes])
}

#[inline(never)]
pub(super) fn validation<'a, 'w>(storage: &'w mut [u8]) -> &'w mut validation_workspace<'a> {
    assert_eq!(storage.len(), validation_bytes);
    let pointer = storage.as_mut_ptr().cast::<validation_workspace<'a>>();
    assert!(pointer.is_aligned());
    // SAFETY: The validated span is aligned, exactly one workspace wide and
    // exclusively borrowed. Initialize typed fields before exposing a reference.
    unsafe {
        pointer.write(validation_workspace::new());
        &mut *pointer
    }
}

#[inline(never)]
pub(super) fn execution<'a, 'w>(storage: &'w mut [u8]) -> &'w mut execution_workspace<'a> {
    assert_eq!(storage.len(), execution_bytes);
    let pointer = storage.as_mut_ptr().cast::<execution_workspace<'a>>();
    assert!(pointer.is_aligned());
    // SAFETY: This separate, aligned span is exactly one workspace wide and
    // exclusively borrowed. All typed fields are initialized before the use.
    unsafe {
        pointer.write(execution_workspace::new());
        &mut *pointer
    }
}
