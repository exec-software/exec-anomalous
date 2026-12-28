#![forbid(unsafe_code)]

//! Evidence for a transient thread pointer in the original caller stack.
//! A witness carries no copy, reply or FS authority. Each observation requires
//! the live suspended call again, including after a change of sequence.

use crate::arch::x86_64::{mapping_plan::user_address_limit, paging::page_size};
use crate::identity::task_identity;
use crate::scheduler::{scheduler_call_authorization, scheduler_table};
use crate::task::{task_bounds, task_table};

const span_bytes: usize = 72;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct witness {
    caller: task_identity,
    veil: task_identity,
    lifetime: [u64; 2],
    root: u64,
    stack: [u64; 3],
    pub(super) base: u64,
    pub(super) bytes: [u8; span_bytes],
}

impl witness {
    #[cfg(feature = "android_linker_test")]
    pub(super) fn guard_matches(&self, live: &Self, guard: &[u8; 8]) -> bool {
        self.bytes[40..48] == [0; 8] && *guard != [0; 8] && live.bytes[40..48] == *guard
    }

    pub(super) fn verify(&self, other: &Self) -> Result<(), &'static str> {
        if self != other {
            return Err("android_stack_changed");
        }
        Ok(())
    }
}

fn admits(start: u64, end: u64, base: u64) -> bool {
    let Some(limit) = base.checked_add(span_bytes as u64) else {
        return false;
    };
    start != 0
        && end <= user_address_limit
        && base.is_multiple_of(8)
        && start <= base
        && limit <= end
        && base / page_size == (limit - 1) / page_size
}

fn capture(
    tasks: &task_table,
    scheduler: &scheduler_table,
    authorization: &scheduler_call_authorization,
    admitted: task_bounds,
    root: u64,
    base: u64,
    read: impl FnOnce(&mut [u8; span_bytes]) -> Result<(), &'static str>,
) -> Result<witness, &'static str> {
    scheduler
        .validate_call_authorization(tasks, authorization)
        .map_err(|_| "android_stack_authority")?;
    let caller = authorization.caller();
    let bounds = tasks
        .snapshot(caller)
        .map_err(|_| "android_stack_caller")?
        .bounds();
    if bounds != admitted || root == 0 || !root.is_multiple_of(page_size) {
        return Err("android_stack_owner");
    }
    if !admits(bounds.stack_start(), bounds.stack_end(), base) {
        return Err("android_stack_extent");
    }

    let mut bytes = [0; span_bytes];
    read(&mut bytes)?;
    // Each scheduler check authenticates its own sequence. Only the owner
    // and service remain constant when the caller later enters the veil again.
    let [owner, service, _, _] = authorization.correlation_words();
    Ok(witness {
        caller,
        veil: authorization.veil(),
        lifetime: [owner, service],
        root,
        stack: [
            bounds.stack_start(),
            bounds.stack_end(),
            bounds.initial_stack_pointer(),
        ],
        base,
        bytes,
    })
}

#[cfg(not(test))]
pub(super) fn observe(
    execution: &mut crate::arch::x86_64::owned_execution::owned_execution_group<3>,
    tasks: &task_table,
    circles: &crate::circle::circle_table,
    scheduler: &scheduler_table,
    authorization: &scheduler_call_authorization,
    base: u64,
) -> Result<witness, &'static str> {
    // Slot zero owns the original nine-region image. No subsequent mapping
    // may supply or shadow this stack. Both copy operations independently
    // authenticate the retained caller, saved frame, roots and page path.
    if execution.has_loader_mapping() {
        return Err("android_stack_mapping");
    }
    let admitted = execution.admission(0)?.bounds();
    let root = execution.root(0)?;
    capture(
        tasks,
        scheduler,
        authorization,
        admitted,
        root,
        base,
        |bytes| {
            execution
                .preflight_to_suspended_caller(
                    tasks,
                    circles,
                    scheduler,
                    authorization,
                    base,
                    bytes.len(),
                )
                .map_err(|_| "android_stack_writable")?;
            execution
                .copy_from_suspended_caller(tasks, circles, scheduler, authorization, base, bytes)
                .map_err(|_| "android_stack_readable")
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circle::circle_table;
    use crate::identity::fixture_principal_id;
    use crate::task::{synthetic_origin_metadata, task_binding};

    const start: u64 = 0x7fff_0000_0000;
    const end: u64 = start + 65536;
    const base: u64 = end - 0x1d8;

    #[test]
    fn span_stays_in_one_owned_page_and_clear_of_both_guards() {
        assert!(admits(start, end, base));
        assert!(admits(start, end, start));
        assert!(admits(start, end, start + page_size - 72));
        assert!(admits(start, end, end - 72));
        for address in [
            0,
            0x4000_0000,
            start - 8,
            start + 1,
            start + page_size - 64,
            end - 64,
            end,
            u64::MAX - 7,
        ] {
            assert!(!admits(start, end, address), "{address:#x}");
        }
        assert!(!admits(0, page_size, 8));
        assert!(!admits(
            user_address_limit,
            user_address_limit + page_size,
            user_address_limit
        ));
    }

    #[test]
    fn reobserve_requires_a_live_call_and_the_exact_same_owner_and_bytes() {
        let mut circles = circle_table::new();
        let mut tasks = task_table::new();
        let mut scheduler = scheduler_table::new(3).unwrap();
        let bounds = task_bounds::new(0x1000, 0x2000, 0x1000, start, end, end - 256).unwrap();
        let ids: [_; 3] = core::array::from_fn(|i| {
            let circle = circles.create().unwrap();
            let binding = task_binding::new(
                circle,
                fixture_principal_id::new(i as u64 + 1).unwrap(),
                synthetic_origin_metadata::human_role_fixture,
                bounds,
            );
            let id = tasks.create(&mut circles, binding).unwrap();
            scheduler.admit(&mut circles, &mut tasks, id).unwrap();
            id
        });
        scheduler.start_next(&mut tasks).unwrap();
        let mut pending = None;
        let mut waiting = None;
        let mut previous: Option<witness> = None;
        let mut first_sequence = None;
        for _ in 0..2 {
            scheduler
                .prepare_call_handoff(&mut tasks, ids[0], ids[2], &mut waiting, &mut pending)
                .unwrap()
                .commit();
            let call = pending.as_ref().unwrap();
            let read = |bytes: &mut [u8; span_bytes]| {
                bytes.fill(0xa5);
                Ok(())
            };
            let sample = || capture(&tasks, &scheduler, call, bounds, 0x3000, base, read).unwrap();
            let observed = sample();
            observed.verify(&sample()).unwrap();
            #[cfg(feature = "android_linker_test")]
            {
                let mut original = observed;
                original.bytes[40..48].fill(0);
                let guard = [0xa5; 8];
                assert!(!original.guard_matches(&original, &[0; 8]));
                assert!(!observed.guard_matches(&observed, &guard));
                for i in 0..span_bytes {
                    let mut current = observed;
                    current.bytes[i] ^= 1;
                    let matches = original.guard_matches(&current, &guard);
                    current.bytes[40..48].fill(0);
                    assert!(!matches || original.verify(&current).is_err());
                }
                assert!(original.guard_matches(&observed, &guard));
            }
            if let Some(first) = previous {
                assert_ne!(first_sequence, Some(call.sequence()));
                first.verify(&observed).unwrap();
            }
            previous = Some(observed);
            first_sequence = Some(call.sequence());
            for index in 0..span_bytes {
                let mut changed = observed;
                changed.bytes[index] ^= 1;
                assert!(observed.verify(&changed).is_err());
            }
            let moved = capture(&tasks, &scheduler, call, bounds, 0x3000, base + 8, read).unwrap();
            assert!(observed.verify(&moved).is_err());
            let replaced = capture(&tasks, &scheduler, call, bounds, 0x4000, base, read).unwrap();
            assert!(observed.verify(&replaced).is_err());
            let mut changed = observed;
            changed.caller = ids[1];
            assert!(observed.verify(&changed).is_err());
            changed = observed;
            changed.lifetime[0] ^= 1;
            assert!(observed.verify(&changed).is_err());

            let foreign = scheduler_table::new(3).unwrap();
            assert_eq!(
                capture(&tasks, &foreign, call, bounds, 0x3000, base, |_| panic!()),
                Err("android_stack_authority")
            );
            let denied = |claimed, root, address| {
                capture(&tasks, &scheduler, call, claimed, root, address, |_| {
                    panic!("invalid stack proposal reached user access")
                })
            };
            let wrong = task_bounds::new(0x1000, 0x2000, 0x1000, start, end, end).unwrap();
            assert_eq!(denied(wrong, 0x3000, base), Err("android_stack_owner"));
            assert_eq!(denied(bounds, 0x3001, base), Err("android_stack_owner"));
            assert_eq!(
                denied(bounds, 0x3000, start - 8),
                Err("android_stack_extent")
            );
            let failed = capture(&tasks, &scheduler, call, bounds, 0x3000, base, |bytes| {
                bytes[0] = 1;
                Err("no_access")
            });
            assert_eq!(failed, Err("no_access"));
            let prepared = scheduler
                .prepare_call_reply(&mut tasks, &mut pending, &mut waiting)
                .unwrap();
            let final_check = capture(
                prepared.tasks(),
                prepared.scheduler(),
                prepared.authorization(),
                bounds,
                0x3000,
                base,
                read,
            )
            .unwrap();
            observed.verify(&final_check).unwrap();
            prepared.commit();
        }
    }
}
