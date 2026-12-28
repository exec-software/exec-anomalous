use super::*;
use crate::circle::circle_table;
use crate::identity::{circle_id, fixture_principal_id};
use crate::task::{synthetic_origin_metadata, task_binding, task_bounds};

fn id(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}

fn key(store: u64, object: u64, version: u64) -> object_version {
    object_version {
        store: id(store),
        object: id(object),
        version: id(version),
    }
}

fn binding(circle: circle_id) -> task_binding {
    task_binding::new(
        circle,
        fixture_principal_id::new(1).unwrap(),
        synthetic_origin_metadata::receiver_role_fixture,
        task_bounds::new(1, 2, 1, 3, 4, 4).unwrap(),
    )
}

fn running() -> (circle_table, task_table, task_identity) {
    let mut circles = circle_table::new();
    let circle = circles.create().unwrap();
    let mut tasks = task_table::new();
    let task = tasks.create(&mut circles, binding(circle)).unwrap();
    tasks.start(task).unwrap();
    (circles, tasks, task)
}

#[test]
fn protected_origin_cannot_be_relabelled_and_keys_are_exact() {
    let (_, mut tasks, service) = running();
    let mut table = object_table::<4, 1>::new(id(1));
    let system = key(1, 2, 3);
    table
        .register(&tasks, system, object_owner::kernel, true)
        .unwrap();
    let observed = table.inspect(system).unwrap();
    assert_eq!(observed.origin, object_owner::kernel);
    assert_eq!(
        table.register(&tasks, system, object_owner::user(service), false),
        Err(object_error::duplicate)
    );
    assert_eq!(
        table.reserve(&mut tasks, service, observed),
        Err(object_error::protected)
    );

    for other in [key(2, 2, 3), key(1, 3, 3), key(1, 2, 4)] {
        assert_eq!(table.inspect(other), Err(object_error::untracked));
        assert_eq!(
            table.pin(&mut tasks, object_owner::kernel, other),
            Err(object_error::untracked)
        );
        table
            .register(&tasks, other, object_owner::user(service), false)
            .unwrap();
    }
    assert_eq!(
        table.register(&tasks, key(3, 4, 5), object_owner::kernel, false),
        Err(object_error::capacity_exhausted)
    );
    assert_eq!(table.inspect(system), Ok(observed));
}

#[test]
fn open_and_io_pins_require_distinct_releases_and_invalidate_old_previews() {
    let (mut circles, mut tasks, task) = running();
    let mut table = object_table::<1, 2>::new(id(1));
    let key = key(1, 2, 3);
    let owner = object_owner::user(task);
    table.register(&tasks, key, owner, false).unwrap();
    let idle = table.inspect(key).unwrap();
    let open = table.pin(&mut tasks, owner, key).unwrap();
    let io = table.pin(&mut tasks, object_owner::kernel, key).unwrap();
    let busy = table.inspect(key).unwrap();
    assert_eq!(busy.pin_count(), 2);
    assert_eq!(
        table.pin(&mut tasks, owner, key),
        Err(object_error::capacity_exhausted)
    );
    assert_eq!(
        table.reserve(&mut tasks, task, busy),
        Err(object_error::busy)
    );
    assert_eq!(table.unpin(&mut tasks, owner, io), Err(object_error::stale));
    table.unpin(&mut tasks, owner, open).unwrap();
    assert_eq!(
        table.unpin(&mut tasks, owner, open),
        Err(object_error::stale)
    );
    assert_eq!(table.inspect(key).unwrap().pin_count(), 1);
    table.unpin(&mut tasks, object_owner::kernel, io).unwrap();
    assert_eq!(
        table.reserve(&mut tasks, task, idle),
        Err(object_error::stale)
    );
    tasks.exit(task).unwrap();
    tasks.destroy(&mut circles, task).unwrap();
}

#[test]
fn only_the_running_incarnation_can_acquire_and_exit_does_not_drop_pins() {
    let (mut circles, mut tasks, task) = running();
    let mut table = object_table::<1, 1>::new(id(1));
    let key = key(1, 1, 1);
    let owner = object_owner::user(task);
    let forged = task_identity::new(task.task(), circles.create().unwrap());
    let invalid_task = object_error::task(task_error::stale_identity);
    assert_eq!(
        table.register(&tasks, key, object_owner::user(forged), false),
        Err(invalid_task)
    );
    table.register(&tasks, key, owner, false).unwrap();
    let idle = table.inspect(key).unwrap();
    assert_eq!(table.reserve(&mut tasks, forged, idle), Err(invalid_task));
    assert_eq!(
        table.pin(&mut tasks, object_owner::user(forged), key),
        Err(invalid_task)
    );
    assert_eq!(table.inspect(key), Ok(idle));
    let pin = table.pin(&mut tasks, owner, key).unwrap();
    tasks.exit(task).unwrap();
    assert_eq!(
        tasks.destroy(&mut circles, task),
        Err(task_error::children_live)
    );
    table.unpin(&mut tasks, owner, pin).unwrap();
    assert_eq!(
        table.pin(&mut tasks, owner, key),
        Err(object_error::task(task_error::invalid_state))
    );
    tasks.destroy(&mut circles, task).unwrap();

    let next = tasks.create(&mut circles, binding(task.circle())).unwrap();
    assert_eq!(next.task().slot(), task.task().slot());
    assert_eq!(
        table.pin(&mut tasks, object_owner::user(next), key),
        Err(object_error::task(task_error::invalid_state))
    );
    tasks.start(next).unwrap();
    assert_eq!(table.pin(&mut tasks, owner, key), Err(invalid_task));
    assert_eq!(table.inspect(key).unwrap().origin, owner);
    let fresh = table
        .pin(&mut tasks, object_owner::user(next), key)
        .unwrap();
    assert_eq!(
        table.unpin(&mut tasks, object_owner::user(next), pin),
        Err(object_error::stale)
    );
    table
        .unpin(&mut tasks, object_owner::user(next), fresh)
        .unwrap();
}

#[test]
fn uncertain_publication_keeps_exclusion_even_after_the_service_faults() {
    let (mut circles, mut tasks, service) = running();
    let mut table = object_table::<2, 2>::new(id(1));
    let old = key(1, 1, 1);
    let live = key(1, 1, 2);
    for version in [old, live] {
        table
            .register(&tasks, version, object_owner::kernel, false)
            .unwrap();
    }
    let ticket = table
        .reserve(&mut tasks, service, table.inspect(old).unwrap())
        .unwrap();
    let fence = table.inspect(old).unwrap();
    assert!(fence.reserved());
    assert_eq!(
        table.reserve(&mut tasks, service, fence),
        Err(object_error::busy)
    );
    assert_eq!(
        table.pin(&mut tasks, object_owner::user(service), old),
        Err(object_error::busy)
    );
    let other = table.pin(&mut tasks, object_owner::kernel, live).unwrap();
    let wrong = task_identity::new(service.task(), circles.create().unwrap());
    assert_eq!(
        table.settle(&mut tasks, wrong, ticket, object_outcome::retained),
        Err(object_error::stale)
    );
    tasks.fault_unscheduled(service).unwrap();
    assert_eq!(
        table.settle(&mut tasks, service, ticket, object_outcome::unknown),
        Err(object_error::uncertain)
    );
    assert_eq!(table.inspect(old), Ok(fence));
    assert_eq!(
        table.pin(&mut tasks, object_owner::kernel, old),
        Err(object_error::busy)
    );
    assert_eq!(
        tasks.destroy(&mut circles, service),
        Err(task_error::children_live)
    );
    table
        .settle(&mut tasks, service, ticket, object_outcome::reclaimed)
        .unwrap();
    assert_eq!(table.inspect(old), Err(object_error::untracked));
    assert_eq!(table.inspect(live).unwrap().pin_count(), 1);
    table
        .unpin(&mut tasks, object_owner::kernel, other)
        .unwrap();
    tasks.destroy(&mut circles, service).unwrap();
}

#[test]
fn abort_reuse_and_replacement_each_invalidate_old_reservations() {
    let (_, mut tasks, service) = running();
    let mut table = object_table::<1, 1>::new(id(1));
    let key = key(1, 2, 3);
    table
        .register(&tasks, key, object_owner::kernel, false)
        .unwrap();
    let before = table.inspect(key).unwrap();
    let first = table.reserve(&mut tasks, service, before).unwrap();
    table
        .settle(&mut tasks, service, first, object_outcome::retained)
        .unwrap();
    assert_eq!(
        table.reserve(&mut tasks, service, before),
        Err(object_error::stale)
    );
    let retry = table
        .reserve(&mut tasks, service, table.inspect(key).unwrap())
        .unwrap();
    assert_eq!(
        table.settle(&mut tasks, service, first, object_outcome::reclaimed),
        Err(object_error::stale)
    );
    table
        .settle(&mut tasks, service, retry, object_outcome::reclaimed)
        .unwrap();
    table
        .register(&tasks, key, object_owner::kernel, false)
        .unwrap();
    assert_eq!(
        table.reserve(&mut tasks, service, before),
        Err(object_error::stale)
    );
    assert_eq!(
        table.settle(&mut tasks, service, retry, object_outcome::reclaimed),
        Err(object_error::stale)
    );

    let mut replacement = object_table::<1, 1>::new(id(2));
    replacement
        .register(&tasks, key, object_owner::kernel, false)
        .unwrap();
    assert_eq!(
        replacement.reserve(&mut tasks, service, before),
        Err(object_error::stale)
    );
    let fresh = replacement
        .reserve(&mut tasks, service, replacement.inspect(key).unwrap())
        .unwrap();
    assert_eq!(
        replacement.settle(&mut tasks, service, first, object_outcome::reclaimed),
        Err(object_error::stale)
    );
    replacement
        .settle(&mut tasks, service, fresh, object_outcome::retained)
        .unwrap();
}

#[test]
fn generation_exhaustion_refuses_all_acquisitions_but_preserves_teardown() {
    let (mut circles, mut tasks, task) = running();
    let mut table = object_table::<3, 2>::new(id(1));
    let a = key(1, 1, 1);
    let b = key(1, 1, 2);
    let owner = object_owner::user(task);
    table.register(&tasks, a, owner, false).unwrap();
    table.register(&tasks, b, owner, false).unwrap();
    table.sequence = u64::MAX - 2;
    let pin = table.pin(&mut tasks, owner, a).unwrap();
    let ticket = table
        .reserve(&mut tasks, task, table.inspect(b).unwrap())
        .unwrap();
    table.unpin(&mut tasks, owner, pin).unwrap();
    table
        .settle(&mut tasks, task, ticket, object_outcome::retained)
        .unwrap();
    let before = table.inspect(a).unwrap();
    let exhausted = object_error::generation_exhausted;
    assert_eq!(
        table.register(&tasks, key(1, 1, 3), owner, false),
        Err(exhausted)
    );
    assert_eq!(table.pin(&mut tasks, owner, a), Err(exhausted));
    assert_eq!(table.reserve(&mut tasks, task, before), Err(exhausted));
    assert_eq!(table.inspect(a), Ok(before));
    tasks.exit(task).unwrap();
    tasks.destroy(&mut circles, task).unwrap();
}
