//! Prepublication DATA ownership proof through the real physical alias.
//! No zero-backed PTE is installed and no Linux request is completed here.

use core::{
    cell::UnsafeCell,
    fmt::Write,
    sync::atomic::{AtomicBool, Ordering},
};

use super::mapping_plan::{mapping_budget, mapping_plan, mapping_request, reserved_request};
use super::memory_test::fail;
use super::owned_mapping::zero_backing::zero_backing;
use super::owned_mapping::{mapping_memory, staged_mapping};
use super::owned_source::source_memory;
use super::paging::{self, cache_policy, page_permissions, page_size};
use super::physical_access::bootstrap_physical_access;
use crate::console::serial_port;
use crate::memory::physical::{frame_accounting, frame_allocator, physical_range};

const original_pages: u64 = 520;
const virtual_pages: u64 = 531;
const source_bytes: u64 = 2_129_424;
const first_snapshot_page: u64 = 512;
const snapshot_pages: usize = 6;
const first_zero_page: u64 = first_snapshot_page + snapshot_pages as u64;
const requested_bytes: u64 = 0xcd90;
const fresh_pages: usize = requested_bytes.div_ceil(page_size) as usize;
const replaced_pages: u64 = original_pages - first_zero_page;
const newly_backed_pages: u64 = virtual_pages - original_pages;
const table_frames: usize = 5;
const mapping_base: u64 = 1 << 32;
const _: () = assert!(source_bytes.div_ceil(page_size) == original_pages);
const _: () = assert!(first_zero_page + fresh_pages as u64 == virtual_pages);

struct private_scratch(UnsafeCell<([u8; 4096], [u8; 4096])>);
// SAFETY: A one-use claim below guards this proof's sole-BSP, IF-clear storage.
unsafe impl Sync for private_scratch {}
static scratch: private_scratch = private_scratch(UnsafeCell::new(([0; 4096], [0; 4096])));
static claimed: AtomicBool = AtomicBool::new(false);

pub(super) fn run(allocator: &mut frame_allocator<'_>, kernel_cr3: u64) {
    require(!claimed.swap(true, Ordering::SeqCst), "zero_backing_once");
    // SAFETY: The one-use guard, sole BSP and disabled interrupts exclude aliases.
    let buffers = unsafe { &mut *scratch.0.get() };
    let initial = allocator.accounting();
    require(
        initial.active_leases == 0 && initial.bound_leases == 0,
        "zero_backing_initial",
    );
    let mut access = bootstrap_physical_access::new();
    // SAFETY: The memory profile retains Threshold's root and reserved alias tables.
    require(unsafe { access.install() }.is_ok(), "zero_backing_alias");
    let mut original = staged_mapping::new(plan());
    // SAFETY: Exclusive allocator and independently retained alias; no root selected.
    require(
        unsafe { original.build(allocator, &mut access) }.is_ok(),
        "zero_backing_original",
    );
    let original_range = original
        .data_range(0)
        .unwrap_or_else(|| fail("zero_backing_data"));
    require(
        original_range.length == original_pages * page_size,
        "zero_backing_original_extent",
    );
    let baseline = allocator.accounting();
    require(
        baseline.data_owned == original_pages as usize
            && baseline.table_owned == table_frames
            && baseline.active_leases == 2
            && baseline.bound_leases == 2,
        "zero_backing_original_accounting",
    );
    initialize_original(original_range, &mut access, buffers);

    {
        let mut owner = owner(&original);
        // SAFETY: Original owner is borrowed; both DATA allocations are private,
        // and these static scratch pages are disjoint from allocator-owned RAM.
        require(
            unsafe { owner.prepare(allocator, &mut access, (&mut buffers.0, &mut buffers.1)) }
                .is_ok(),
            "zero_backing_prepare",
        );
        wiped(buffers);
        require(
            owner.is_ready()
                && owner.retained_pages() == fresh_pages + snapshot_pages
                && owner.retained_leases() == 2
                && owner.copied_bytes() == snapshot_pages as u64 * page_size,
            "zero_backing_ready",
        );
        let live = allocator.accounting();
        require(
            live.data_owned == original_pages as usize + fresh_pages + snapshot_pages
                && live.table_owned == table_frames
                && live.active_leases == 4
                && live.bound_leases == 4
                && live.free + live.data_owned + live.table_owned == initial.free,
            "zero_backing_live_accounting",
        );
        let mut serial = serial_port::com1();
        serial.initialize();
        let _ = writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.memory_test.zero_backing.ready","level":"info","original_pages":{},"virtual_pages":{},"first_snapshot_page":{},"first_zero_page":{},"replaced_pages":{},"newly_backed_pages":{},"fresh_pages":{},"snapshot_pages":{},"data_owned_frames":{},"table_owned_frames":{},"active_leases":4,"bound_leases":4,"free_frames":{}}}"#,
            original_pages,
            virtual_pages,
            first_snapshot_page,
            first_zero_page,
            replaced_pages,
            newly_backed_pages,
            fresh_pages,
            snapshot_pages,
            live.data_owned,
            live.table_owned,
            live.free,
        );
        // SAFETY: All allocations remain exclusively owned and unpublished.
        require(
            unsafe {
                owner.verify_initial(allocator, &mut access, (&mut buffers.0, &mut buffers.1))
            }
            .is_ok(),
            "zero_backing_initial_bytes",
        );
        wiped(buffers);
        // SAFETY: No PTE, copy admission or hardware consumer references these leases.
        require(
            unsafe { owner.cleanup(allocator, &mut access) }.is_ok(),
            "zero_backing_release",
        );
        require(
            owner.retained_leases() == 0 && owner.retained_pages() == 0,
            "zero_backing_empty",
        );
    }
    restored(allocator, &original, &mut access, baseline, kernel_cr3);

    // A failed clear may already have changed the entire free extent. Only
    // successful allocator acquisitions count as leases; previous ones survive.
    for failure in 0..2 {
        let mut owner = owner(&original);
        let mut injected = fault_access::new(&mut access);
        injected.fail_clear = Some(failure);
        require(
            unsafe { owner.prepare(allocator, &mut injected, (&mut buffers.0, &mut buffers.1)) }
                .is_err(),
            "zero_backing_allocation_injection",
        );
        wiped(buffers);
        require(
            !owner.is_ready()
                && owner.retained_leases() == failure
                && allocator.accounting().active_leases == baseline.active_leases + failure,
            "zero_backing_allocation_retained",
        );
        injected.fail_clear = None;
        require(
            unsafe { owner.cleanup(allocator, &mut injected) }.is_ok(),
            "zero_backing_allocation_cleanup",
        );
        restored(allocator, &original, &mut access, baseline, kernel_cr3);
    }

    // The real alias writes a prefix of the first snapshot chunk, then reports
    // failure. The owner must retain both leases without a ready observation.
    {
        let mut owner = owner(&original);
        let mut injected = fault_access::new(&mut access);
        injected.fail_write = true;
        require(
            unsafe { owner.prepare(allocator, &mut injected, (&mut buffers.0, &mut buffers.1)) }
                .is_err(),
            "zero_backing_snapshot_injection",
        );
        wiped(buffers);
        require(
            !owner.is_ready()
                && owner.retained_pages() == fresh_pages + snapshot_pages
                && owner.retained_leases() == 2,
            "zero_backing_snapshot_retained",
        );
        require(
            unsafe { owner.cleanup(allocator, &mut injected) }.is_ok(),
            "zero_backing_snapshot_cleanup",
        );
    }
    restored(allocator, &original, &mut access, baseline, kernel_cr3);

    // Observe corruption without repairing it inside the owner. The final
    // fresh byte lies in the actual request's 624-byte rounded tail. The old
    // writable byte is restored only by this fixture after rejection, allowing
    // an independent complete original-byte check below.
    for corrupted in 0..3 {
        let mut owner = owner(&original);
        require(
            unsafe { owner.prepare(allocator, &mut access, (&mut buffers.0, &mut buffers.1)) }
                .is_ok(),
            "zero_backing_corruption_prepare",
        );
        wiped(buffers);
        let target = match corrupted {
            0 => owner.fresh_range().unwrap().end().unwrap() - 8,
            1 => owner.snapshot_range().unwrap().end().unwrap() - 8,
            _ => {
                original_range.base + (first_snapshot_page + snapshot_pages as u64) * page_size - 8
            }
        };
        // SAFETY: Each selected complete word belongs to an exclusively retained
        // private DATA lease. No guest or table references fresh/snapshot storage.
        let before = unsafe { access.read_word(target) }
            .unwrap_or_else(|| fail("zero_backing_corruption_read"));
        require(
            unsafe { access.write_word(target, before ^ (1u64 << 56)) },
            "zero_backing_corruption_write",
        );
        require(
            unsafe {
                owner.verify_initial(allocator, &mut access, (&mut buffers.0, &mut buffers.1))
            }
            .is_err()
                && !owner.is_ready(),
            "zero_backing_corruption_rejected",
        );
        wiped(buffers);
        require(
            unsafe { access.read_word(target) } == Some(before ^ (1u64 << 56)),
            "zero_backing_no_repair",
        );
        if corrupted == 2 {
            require(
                unsafe { access.write_word(target, before) },
                "zero_backing_restore_fixture_byte",
            );
        }
        require(
            unsafe { owner.cleanup(allocator, &mut access) }.is_ok(),
            "zero_backing_corruption_cleanup",
        );
        restored(allocator, &original, &mut access, baseline, kernel_cr3);
    }

    for failure in 0..2 {
        let mut owner = owner(&original);
        require(
            unsafe { owner.prepare(allocator, &mut access, (&mut buffers.0, &mut buffers.1)) }
                .is_ok(),
            "zero_backing_cleanup_prepare",
        );
        wiped(buffers);
        let mut injected = fault_access::new(&mut access);
        injected.fail_clear = Some(failure);
        require(
            unsafe { owner.cleanup(allocator, &mut injected) }.is_err(),
            "zero_backing_cleanup_injection",
        );
        require(
            !owner.is_ready()
                && owner.retained_leases() == 2 - failure
                && allocator.accounting().active_leases == baseline.active_leases + 2 - failure,
            "zero_backing_cleanup_retained",
        );
        injected.fail_clear = None;
        require(
            unsafe { owner.cleanup(allocator, &mut injected) }.is_ok(),
            "zero_backing_cleanup_retry",
        );
        require(
            owner.retained_leases() == 0 && owner.retained_pages() == 0,
            "zero_backing_cleanup_empty",
        );
        restored(allocator, &original, &mut access, baseline, kernel_cr3);
    }
    inspect_original(original_range, &mut access, buffers);
    let mut serial = serial_port::com1();
    serial.initialize();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.memory_test.zero_backing.verified","level":"info","requested_bytes":{},"rounded_tail_bytes":{},"zero_bytes":{},"snapshot_bytes":{},"original_bytes":{},"fresh_corruption_rejections":1,"snapshot_corruption_rejections":1,"original_corruption_rejections":1,"allocation_failures":2,"snapshot_failures":1,"cleanup_failures":2,"cleanup_retries":2,"scratch_cleared":true,"original_preserved":true,"unpublished":true}}"#,
        requested_bytes,
        fresh_pages as u64 * page_size - requested_bytes,
        fresh_pages as u64 * page_size,
        snapshot_pages as u64 * page_size,
        original_pages * page_size,
    );

    // SAFETY: All backing owners are gone after explicit cleanup. The unchanged
    // original mapping was never activated or published; alias remains live.
    require(
        unsafe { original.cleanup(allocator, &mut access) }.is_ok(),
        "zero_backing_original_cleanup",
    );
    require(
        allocator.accounting() == initial && original.retained_leases() == 0,
        "zero_backing_final_accounting",
    );
    require(
        unsafe { access.remove() }.is_ok()
            && !access.is_current()
            && paging::read_cr3() == kernel_cr3,
        "zero_backing_alias_remove",
    );
    wiped(buffers);
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.memory_test.zero_backing.released","level":"info","free_frames":{},"initial_free_frames":{},"data_owned_frames":0,"table_owned_frames":0,"active_leases":0,"bound_leases":0,"window_removed":true,"kernel_cr3_restored":true}}"#,
        initial.free, initial.free
    );
}

fn owner(original: &staged_mapping) -> zero_backing<'_> {
    zero_backing::new(
        original,
        fresh_pages,
        0,
        first_snapshot_page * page_size,
        snapshot_pages,
    )
    .unwrap_or_else(|_| fail("zero_backing_shape"))
}

fn plan() -> mapping_plan {
    mapping_plan::new(
        &[mapping_request {
            virtual_address: mapping_base,
            page_count: original_pages,
            permissions: page_permissions {
                user: true,
                writable: false,
                executable: false,
                cache: cache_policy::write_back,
            },
        }],
        &[reserved_request {
            virtual_address: mapping_base + original_pages * page_size,
            page_count: newly_backed_pages,
        }],
        mapping_budget {
            data_pages: original_pages,
            table_frames,
        },
    )
    .unwrap_or_else(|_| fail("zero_backing_plan"))
}

fn original_byte(offset: u64) -> u8 {
    if (first_snapshot_page * page_size..first_zero_page * page_size).contains(&offset) {
        (offset as u8)
            .wrapping_mul(37)
            .wrapping_add((offset >> 12) as u8)
            .wrapping_add(0x5b)
    } else if (first_zero_page * page_size..source_bytes).contains(&offset) {
        // The pages to be displaced remain independently observable. Only the
        // initialized prefix is patterned; the old page's slack stays zero.
        (offset as u8)
            .wrapping_mul(23)
            .wrapping_add((offset >> 12) as u8)
            .wrapping_add(0xa3)
    } else {
        0
    }
}

fn initialize_original(
    range: physical_range,
    access: &mut bootstrap_physical_access,
    buffers: &mut ([u8; 4096], [u8; 4096]),
) {
    for page in first_snapshot_page..original_pages {
        for (index, byte) in buffers.0.iter_mut().enumerate() {
            *byte = original_byte(page * page_size + index as u64);
        }
        // SAFETY: Exact private original page; the proof never activates its root.
        require(
            unsafe {
                source_memory::write(
                    access,
                    physical_range::new(range.base + page * page_size, page_size),
                    &buffers.0,
                )
            },
            "zero_backing_initialize",
        );
    }
    wipe(buffers);
    inspect_original(range, access, buffers);
}

fn inspect_original(
    range: physical_range,
    access: &mut bootstrap_physical_access,
    buffers: &mut ([u8; 4096], [u8; 4096]),
) {
    for page in 0..original_pages {
        // SAFETY: Whole original lease remains retained and scratch is disjoint.
        require(
            unsafe {
                source_memory::read(
                    access,
                    physical_range::new(range.base + page * page_size, page_size),
                    &mut buffers.0,
                )
            },
            "zero_backing_original_read",
        );
        for (index, byte) in buffers.0.iter().enumerate() {
            require(
                *byte == original_byte(page * page_size + index as u64),
                "zero_backing_original_changed",
            );
        }
    }
    wipe(buffers);
}

fn wipe(buffers: &mut ([u8; 4096], [u8; 4096])) {
    for byte in buffers.0.iter_mut().chain(buffers.1.iter_mut()) {
        // SAFETY: Exclusive static scratch; clear every initialized byte.
        unsafe { core::ptr::write_volatile(byte, 0) };
    }
    wiped(buffers);
}

fn wiped(buffers: &([u8; 4096], [u8; 4096])) {
    require(
        buffers.0.iter().chain(buffers.1.iter()).all(|b| *b == 0),
        "zero_backing_scratch",
    );
}

fn restored(
    allocator: &frame_allocator<'_>,
    original: &staged_mapping,
    access: &mut bootstrap_physical_access,
    baseline: frame_accounting,
    kernel_cr3: u64,
) {
    require(
        allocator.accounting() == baseline
            && access.is_current()
            && paging::read_cr3() == kernel_cr3,
        "zero_backing_restored",
    );
    // SAFETY: Exact retained inactive original tree, unaffected by DATA operations.
    require(
        unsafe { original.verify_inactive(allocator, access) }.is_ok(),
        "zero_backing_original_tree",
    );
}

fn require(condition: bool, reason: &str) {
    if !condition {
        fail(reason);
    }
}

struct fault_access<'a> {
    access: &'a mut bootstrap_physical_access,
    clear_count: usize,
    fail_clear: Option<usize>,
    fail_write: bool,
}

impl<'a> fault_access<'a> {
    fn new(access: &'a mut bootstrap_physical_access) -> Self {
        Self {
            access,
            clear_count: 0,
            fail_clear: None,
            fail_write: false,
        }
    }
}

// SAFETY: Delegates only authorized ranges. Failed operations may modify them,
// but never fabricate a successful read, clear or write or touch unrelated RAM.
unsafe impl source_memory for fault_access<'_> {
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
        let failure = self.fail_clear == Some(self.clear_count);
        self.clear_count += 1;
        // SAFETY: Forward the exclusive allocator initialization/release contract.
        let cleared = unsafe { mapping_memory::clear_and_verify(self.access, range) };
        cleared && !failure
    }

    unsafe fn write(&mut self, range: physical_range, bytes: &[u8]) -> bool {
        if self.fail_write {
            self.fail_write = false;
            let count = bytes.len().min(64);
            // SAFETY: Authorized prefix; report failure regardless of outcome.
            let _ = unsafe {
                source_memory::write(
                    self.access,
                    physical_range::new(range.base, count as u64),
                    &bytes[..count],
                )
            };
            return false;
        }
        // SAFETY: Forward the exact exclusive write contract.
        unsafe { source_memory::write(self.access, range, bytes) }
    }

    unsafe fn read(&mut self, range: physical_range, bytes: &mut [u8]) -> bool {
        // SAFETY: Forward the exact retained read contract.
        unsafe { source_memory::read(self.access, range, bytes) }
    }
}
