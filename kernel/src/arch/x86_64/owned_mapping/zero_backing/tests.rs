extern crate std;

use super::*;
use crate::arch::x86_64::mapping_plan::{mapping_budget, mapping_request, reserved_request};
use crate::arch::x86_64::paging::{cache_policy, page_permissions};
use crate::boot_omen::memory_region;
use std::{vec, vec::Vec};

const frame_count: usize = 1024;
const base: u64 = 1 << 32;
const source_length: usize = 2_190_608;
const snapshot_offset: u64 = 526 * page_size;

#[derive(Default)]
struct faults {
    clear: Option<usize>,
    read: Option<usize>,
    write: Option<usize>,
    corrupt_read: Option<usize>,
    after_prefix: bool,
}

struct fake_memory {
    bytes: Vec<u8>,
    clears: usize,
    reads: usize,
    writes: usize,
    faults: faults,
}

impl fake_memory {
    fn new() -> Self {
        Self {
            bytes: vec![0xa5; frame_count * chunk_bytes],
            clears: 0,
            reads: 0,
            writes: 0,
            faults: faults::default(),
        }
    }

    fn reset(&mut self) {
        self.clears = 0;
        self.reads = 0;
        self.writes = 0;
        self.faults = faults::default();
    }

    fn range(&self, range: physical_range) -> &[u8] {
        &self.bytes[range.base as usize..range.end().unwrap() as usize]
    }

    fn clear(&mut self, range: physical_range) -> bool {
        self.clears += 1;
        let Some(end) = range.end() else { return false };
        let Some(bytes) = self.bytes.get_mut(range.base as usize..end as usize) else {
            return false;
        };
        if self.faults.clear == Some(self.clears) {
            if self.faults.after_prefix {
                let half = bytes.len() / 2;
                bytes[..half].fill(0);
            }
            return false;
        }
        bytes.fill(0);
        bytes.iter().all(|byte| *byte == 0)
    }
}

// SAFETY: Bounded private fixture RAM is the only addressable storage. Failures
// may clear a prefix but never report that incomplete clearing succeeded.
unsafe impl mapping_memory for fake_memory {
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
        self.clear(range)
    }
    unsafe fn read_entry(&mut self, table: u64, index: usize) -> Option<u64> {
        if !table.is_multiple_of(page_size) || index >= entries_per_table {
            return None;
        }
        let start = table as usize + index * 8;
        Some(u64::from_le_bytes(
            self.bytes.get(start..start + 8)?.try_into().ok()?,
        ))
    }
    unsafe fn write_entry(&mut self, table: u64, index: usize, value: u64) -> bool {
        if !table.is_multiple_of(page_size) || index >= entries_per_table {
            return false;
        }
        let start = table as usize + index * 8;
        let Some(bytes) = self.bytes.get_mut(start..start + 8) else {
            return false;
        };
        bytes.copy_from_slice(&value.to_le_bytes());
        true
    }
    fn active_root(&self) -> u64 {
        frame_count as u64 * page_size
    }
}

// SAFETY: Successful I/O covers the complete supplied extent and bounded
// nonaliasing slice. False results may copy a prefix. The corruption hook
// injects an actual stored-byte fault before a truthful complete read; it never
// fabricates successful readback bytes or claims failed writes succeeded.
unsafe impl source_memory for fake_memory {
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
        self.clear(range)
    }
    unsafe fn write(&mut self, range: physical_range, source: &[u8]) -> bool {
        self.writes += 1;
        let Some(end) = range.end() else { return false };
        let Some(bytes) = self.bytes.get_mut(range.base as usize..end as usize) else {
            return false;
        };
        if bytes.len() != source.len() {
            return false;
        }
        if self.faults.write == Some(self.writes) {
            if self.faults.after_prefix {
                let half = bytes.len() / 2;
                bytes[..half].copy_from_slice(&source[..half]);
            }
            return false;
        }
        bytes.copy_from_slice(source);
        true
    }
    unsafe fn read(&mut self, range: physical_range, destination: &mut [u8]) -> bool {
        self.reads += 1;
        let Some(end) = range.end() else { return false };
        let Some(bytes) = self.bytes.get_mut(range.base as usize..end as usize) else {
            return false;
        };
        if bytes.len() != destination.len() {
            return false;
        }
        if self.faults.read == Some(self.reads) {
            if self.faults.after_prefix {
                let half = bytes.len() / 2;
                destination[..half].copy_from_slice(&bytes[..half]);
            }
            return false;
        }
        if self.faults.corrupt_read == Some(self.reads) {
            bytes[0] ^= 1;
        }
        destination.copy_from_slice(bytes);
        true
    }
}

fn mapping() -> staged_mapping {
    staged_mapping::new(
        mapping_plan::new(
            &[mapping_request {
                virtual_address: base,
                page_count: 535,
                permissions: page_permissions {
                    user: true,
                    writable: false,
                    executable: false,
                    cache: cache_policy::write_back,
                },
            }],
            &[reserved_request {
                virtual_address: base + 535 * page_size,
                page_count: 10,
            }],
            mapping_budget {
                data_pages: 535,
                table_frames: 8,
            },
        )
        .unwrap(),
    )
}

fn allocator(ledger: &mut [u8]) -> frame_allocator<'_> {
    frame_allocator::initialize(
        ledger,
        &[memory_region {
            base: 0,
            length: frame_count as u64 * page_size,
            kind: 1,
            attributes: 1,
        }],
        &[physical_range::new(0, page_size)],
    )
    .unwrap()
}

fn exercise(run: impl FnOnce(&staged_mapping, &mut frame_allocator<'_>, &mut fake_memory)) {
    let mut ledger = vec![0; frame_count];
    let mut allocator = allocator(&mut ledger);
    let initial = allocator.accounting();
    let mut memory = fake_memory::new();
    let mut source = mapping();
    // SAFETY: Private fixture construction, no actual root or hardware use.
    unsafe {
        source.build(&mut allocator, &mut memory).unwrap();
    }
    let data = source.data_range(0).unwrap();
    for (index, byte) in memory.bytes[data.base as usize..data.end().unwrap() as usize]
        .iter_mut()
        .enumerate()
    {
        *byte = if index < source_length {
            ((index * 17 + 31) % 251) as u8
        } else {
            0
        };
    }
    let tables = source.table_range().unwrap();
    let source_before = memory.range(data).to_vec();
    let tables_before = memory.range(tables).to_vec();
    let retained = allocator.accounting();
    memory.reset();
    run(&source, &mut allocator, &mut memory);
    assert_eq!(
        allocator.accounting(),
        retained,
        "every temporary lease must be released explicitly"
    );
    assert_eq!(
        memory.range(data),
        source_before,
        "snapshot operations must preserve the complete old535 pages"
    );
    assert_eq!(
        memory.range(tables),
        tables_before,
        "DATA storage must not change any page table"
    );
    memory.reset();
    // SAFETY: Every zero_backing borrow has ended, and hardware never used it.
    unsafe {
        source.cleanup(&mut allocator, &mut memory).unwrap();
    }
    assert_eq!(allocator.accounting(), initial);
}

fn owner(source: &staged_mapping) -> zero_backing<'_> {
    zero_backing::new(source, 13, 0, snapshot_offset, 6).unwrap()
}

fn clean(
    backing: &mut zero_backing<'_>,
    allocator: &mut frame_allocator<'_>,
    memory: &mut fake_memory,
) {
    memory.faults = faults::default();
    // SAFETY: Fixture never publishes either allocation or exposes any PTE.
    unsafe {
        backing.cleanup(allocator, memory).unwrap();
    }
    assert_eq!(backing.phase(), zero_backing_phase::released);
    assert_eq!(backing.retained_pages(), 0);
    assert_eq!(backing.retained_leases(), 0);
    assert_eq!(backing.fresh_range(), None);
    assert_eq!(backing.snapshot_range(), None);
}

fn erased(left: &[u8; chunk_bytes], right: &[u8; chunk_bytes]) {
    assert!(left.iter().chain(right).all(|byte| *byte == 0));
}

#[test]
fn data_only_backing_retains_thirteen_fresh_and_six_exact_snapshot_pages() {
    exercise(|source, allocator, memory| {
        let before = allocator.accounting();
        let mut backing = owner(source);
        assert!(core::ptr::eq(backing.source, source));
        let (mut left, mut right) = ([0xa5; chunk_bytes], [0x5a; chunk_bytes]);
        // SAFETY: Private fixture and independent scratch, with no consumers.
        unsafe {
            backing
                .prepare(allocator, memory, (&mut left, &mut right))
                .unwrap();
        }
        erased(&left, &right);
        assert!(backing.is_ready());
        assert_eq!(backing.retained_pages(), 19);
        assert_eq!(backing.retained_leases(), 2);
        assert_eq!(backing.copied_bytes(), 6 * page_size);
        assert_eq!(before.free - allocator.accounting().free, 19);
        let fresh = backing.fresh_range().unwrap();
        let snapshot = backing.snapshot_range().unwrap();
        let original = physical_range::new(
            source.data_range(0).unwrap().base + snapshot_offset,
            6 * page_size,
        );
        assert_eq!(fresh.length, 13 * page_size);
        assert_eq!(snapshot.length, 6 * page_size);
        assert!(memory.range(fresh).iter().all(|byte| *byte == 0));
        assert_eq!(memory.range(snapshot), memory.range(original));
        assert_eq!(
            allocator.is_bound(&backing.fresh.as_ref().unwrap().lease),
            Ok(true)
        );
        assert_eq!(
            allocator.is_bound(&backing.snapshot.as_ref().unwrap().lease),
            Ok(true)
        );
        assert_eq!(
            backing.fresh.as_ref().unwrap().lease.purpose(),
            frame_purpose::data
        );
        assert_eq!(
            backing.snapshot.as_ref().unwrap().lease.purpose(),
            frame_purpose::data
        );
        // SAFETY: Same immutable source owner and excluded fresh storage.
        unsafe {
            backing
                .verify_initial(allocator, memory, (&mut left, &mut right))
                .unwrap();
        }
        erased(&left, &right);
        let accounting = allocator.accounting();
        let operations = (memory.clears, memory.reads, memory.writes);
        // Duplicate rejection has no effects and does not revoke intact ready storage.
        assert_eq!(
            unsafe { backing.prepare(allocator, memory, (&mut left, &mut right)) },
            Err(zero_backing_error::invalid_phase)
        );
        assert!(backing.is_ready());
        assert_eq!(allocator.accounting(), accounting);
        assert_eq!((memory.clears, memory.reads, memory.writes), operations);
        clean(&mut backing, allocator, memory);
        assert!(
            memory
                .range(fresh)
                .iter()
                .chain(memory.range(snapshot))
                .all(|byte| *byte == 0)
        );
        // SAFETY: Idempotent cleanup of already released private storage.
        unsafe {
            backing.cleanup(allocator, memory).unwrap();
        }
        assert_eq!(
            unsafe { backing.prepare(allocator, memory, (&mut left, &mut right)) },
            Err(zero_backing_error::invalid_phase)
        );
    });
}

#[test]
fn shape_rejects_zero_overflow_unaligned_absent_region_and_cross_region_extents() {
    exercise(|source, _, _| {
        for (fresh, region, offset, pages) in [
            (0, 0, 0, 1),
            (513, 0, 0, 1),
            (1, 0, 0, 0),
            (1, 0, 0, 513),
            (1, 0, 1, 1),
            (1, 0, u64::MAX & !(page_size - 1), 1),
            (1, 1, 0, 1),
            (1, usize::MAX, 0, 1),
            (1, 0, 535 * page_size, 1),
            (1, 0, 534 * page_size, 2),
        ] {
            assert!(zero_backing::new(source, fresh, region, offset, pages).is_err());
        }
        assert!(zero_backing::new(source, 1, 0, 534 * page_size, 1).is_ok());
        let unbuilt = mapping();
        assert!(matches!(
            zero_backing::new(&unbuilt, 1, 0, 0, 1),
            Err(zero_backing_error::source_extent)
        ));
    });
}

#[test]
fn each_allocation_clear_failure_retains_preceding_lease_and_never_retries_preparation() {
    exercise(|source, allocator, memory| {
        for failing in 1..=2 {
            for after_prefix in [false, true] {
                memory.reset();
                memory.faults.clear = Some(failing);
                memory.faults.after_prefix = after_prefix;
                let mut backing = owner(source);
                let (mut left, mut right) = ([0xa5; chunk_bytes], [0x5a; chunk_bytes]);
                // SAFETY: Private excluded fixture; failed clear reports false.
                assert_eq!(
                    unsafe { backing.prepare(allocator, memory, (&mut left, &mut right)) },
                    Err(zero_backing_error::frame(frame_error::clearing_failed))
                );
                assert_eq!(backing.phase(), zero_backing_phase::failed);
                assert_eq!(backing.retained_pages(), if failing == 1 { 0 } else { 13 });
                assert_eq!(backing.retained_leases(), failing - 1);
                assert_eq!(backing.copied_bytes(), 0);
                erased(&left, &right);
                let calls = memory.clears;
                assert_eq!(
                    unsafe { backing.prepare(allocator, memory, (&mut left, &mut right)) },
                    Err(zero_backing_error::invalid_phase)
                );
                assert_eq!(memory.clears, calls);
                clean(&mut backing, allocator, memory);
            }
        }
    });
}

#[test]
fn each_snapshot_chunk_false_write_retains_both_allocations_and_erases_scratch() {
    exercise(|source, allocator, memory| {
        for page in 0..6 {
            for after_prefix in [false, true] {
                memory.reset();
                memory.faults.write = Some(page + 1);
                memory.faults.after_prefix = after_prefix;
                let mut backing = owner(source);
                let (mut left, mut right) = ([0xa5; chunk_bytes], [0x5a; chunk_bytes]);
                // SAFETY: Complete private source and scratch; false may write a prefix.
                assert_eq!(
                    unsafe { backing.prepare(allocator, memory, (&mut left, &mut right)) },
                    Err(zero_backing_error::snapshot_write)
                );
                assert_eq!(backing.phase(), zero_backing_phase::failed);
                assert_eq!(backing.retained_pages(), 19);
                assert_eq!(backing.retained_leases(), 2);
                assert_eq!(backing.copied_bytes(), page as u64 * page_size);
                erased(&left, &right);
                clean(&mut backing, allocator, memory);
            }
        }
    });
}

#[test]
fn every_capture_recomparison_and_fresh_read_failure_retains_exact_progress() {
    exercise(|source, allocator, memory| {
        // Six source/capture reads, six source/snapshot verification pairs,
        // then all thirteen fresh pages. Every false read may dirty scratch.
        for read in 1..=37 {
            memory.reset();
            memory.faults.read = Some(read);
            memory.faults.after_prefix = true;
            let mut backing = owner(source);
            let (mut left, mut right) = ([0xa5; chunk_bytes], [0x5a; chunk_bytes]);
            let expected = if read > 24 {
                zero_backing_error::fresh_read
            } else if read % 2 == 1 {
                zero_backing_error::source_read
            } else {
                zero_backing_error::snapshot_read
            };
            // SAFETY: Private fixture never exposes either destination owner.
            assert_eq!(
                unsafe { backing.prepare(allocator, memory, (&mut left, &mut right)) },
                Err(expected)
            );
            assert_eq!(backing.phase(), zero_backing_phase::failed);
            assert_eq!(backing.retained_pages(), 19);
            assert_eq!(
                backing.copied_bytes(),
                if read <= 12 {
                    ((read - 1) / 2) as u64 * page_size
                } else {
                    6 * page_size
                }
            );
            erased(&left, &right);
            clean(&mut backing, allocator, memory);
        }
    });
}

#[test]
fn each_snapshot_readback_mismatch_observes_real_corruption_and_blocks_readiness() {
    exercise(|source, allocator, memory| {
        for page in 0..6 {
            memory.reset();
            memory.faults.corrupt_read = Some(2 * (page + 1));
            let mut backing = owner(source);
            let (mut left, mut right) = ([0; chunk_bytes], [0; chunk_bytes]);
            // SAFETY: The fixture injects an actual snapshot memory fault before
            // truthful readback; original source storage remains unchanged.
            assert_eq!(
                unsafe { backing.prepare(allocator, memory, (&mut left, &mut right)) },
                Err(zero_backing_error::snapshot_mismatch)
            );
            assert_eq!(backing.copied_bytes(), page as u64 * page_size);
            assert!(!backing.is_ready());
            assert_eq!(backing.retained_pages(), 19);
            erased(&left, &right);
            clean(&mut backing, allocator, memory);
        }
    });
}

#[test]
fn every_fresh_page_and_rounded_tail_byte_fault_revokes_ready_storage() {
    exercise(|source, allocator, memory| {
        for offset in (0..13)
            .flat_map(|page| [page * chunk_bytes, (page + 1) * chunk_bytes - 1])
            .chain([0xcd90])
        {
            memory.reset();
            let mut backing = owner(source);
            let (mut left, mut right) = ([0; chunk_bytes], [0; chunk_bytes]);
            // SAFETY: Private source and fresh allocation with no consumers.
            unsafe {
                backing
                    .prepare(allocator, memory, (&mut left, &mut right))
                    .unwrap();
            }
            let address = backing.fresh_range().unwrap().base as usize + offset;
            memory.bytes[address] ^= 1;
            assert_eq!(
                unsafe { backing.verify_initial(allocator, memory, (&mut left, &mut right)) },
                Err(zero_backing_error::fresh_nonzero)
            );
            assert_eq!(backing.phase(), zero_backing_phase::failed);
            assert_eq!(backing.retained_pages(), 19);
            erased(&left, &right);
            assert_eq!(
                unsafe { backing.verify_initial(allocator, memory, (&mut left, &mut right)) },
                Err(zero_backing_error::invalid_phase)
            );
            clean(&mut backing, allocator, memory);
        }
    });
}

#[test]
fn every_original_or_snapshot_page_change_is_compared_exactly_after_capture() {
    exercise(|source, allocator, memory| {
        for page in 0..6 {
            for mutate_source in [false, true] {
                memory.reset();
                let mut backing = owner(source);
                let (mut left, mut right) = ([0; chunk_bytes], [0; chunk_bytes]);
                // SAFETY: Initial capture is fully excluded and private.
                unsafe {
                    backing
                        .prepare(allocator, memory, (&mut left, &mut right))
                        .unwrap();
                }
                let range = if mutate_source {
                    backing.source_range().unwrap()
                } else {
                    backing.snapshot_range().unwrap()
                };
                let address = range.base as usize + (page + 1) * chunk_bytes - 1;
                memory.bytes[address] ^= 1;
                assert_eq!(
                    unsafe { backing.verify_initial(allocator, memory, (&mut left, &mut right)) },
                    Err(zero_backing_error::source_changed)
                );
                assert!(!backing.is_ready());
                erased(&left, &right);
                if mutate_source {
                    memory.bytes[address] ^= 1;
                }
                clean(&mut backing, allocator, memory);
            }
        }
    });
}

#[test]
fn each_cleanup_clear_failure_retains_unbound_progress_and_retries_without_reopening() {
    exercise(|source, allocator, memory| {
        for failing in 1..=2 {
            for after_prefix in [false, true] {
                memory.reset();
                let mut backing = owner(source);
                let (mut left, mut right) = ([0; chunk_bytes], [0; chunk_bytes]);
                // SAFETY: Private excluded fixture, no publication.
                unsafe {
                    backing
                        .prepare(allocator, memory, (&mut left, &mut right))
                        .unwrap();
                }
                let fresh = backing.fresh_range().unwrap();
                let snapshot = backing.snapshot_range().unwrap();
                memory.reset();
                memory.faults.clear = Some(failing);
                memory.faults.after_prefix = after_prefix;
                assert_eq!(
                    unsafe { backing.cleanup(allocator, memory) },
                    Err(zero_backing_error::frame(frame_error::clearing_failed))
                );
                assert_eq!(backing.phase(), zero_backing_phase::cleaning);
                assert_eq!(backing.retained_pages(), if failing == 1 { 19 } else { 13 });
                assert_eq!(backing.retained_leases(), if failing == 1 { 2 } else { 1 });
                let failed = if failing == 1 {
                    backing.snapshot.as_ref().unwrap()
                } else {
                    backing.fresh.as_ref().unwrap()
                };
                assert!(!failed.bound);
                assert_eq!(allocator.is_bound(&failed.lease), Ok(false));
                assert!(failed.lease.range().is_some());
                assert_eq!(
                    unsafe { backing.verify_initial(allocator, memory, (&mut left, &mut right)) },
                    Err(zero_backing_error::invalid_phase)
                );
                assert_eq!(
                    unsafe { backing.prepare(allocator, memory, (&mut left, &mut right)) },
                    Err(zero_backing_error::invalid_phase)
                );
                clean(&mut backing, allocator, memory);
                assert!(
                    memory
                        .range(fresh)
                        .iter()
                        .chain(memory.range(snapshot))
                        .all(|byte| *byte == 0)
                );
            }
        }
    });
}

#[test]
fn foreign_allocator_rejects_before_effects_and_cannot_clear_or_release_retained_storage() {
    exercise(|source, allocator, memory| {
        let mut foreign_ledger = vec![0; frame_count];
        let mut foreign = super::tests::allocator(&mut foreign_ledger);
        let mut backing = owner(source);
        let (mut left, mut right) = ([0xa5; chunk_bytes], [0x5a; chunk_bytes]);
        // SAFETY: Intentional foreign-ledger rejection before backend effects.
        assert!(matches!(
            unsafe { backing.prepare(&mut foreign, memory, (&mut left, &mut right)) },
            Err(zero_backing_error::source_owner(_))
        ));
        assert_eq!((memory.clears, memory.reads, memory.writes), (0, 0, 0));
        assert_eq!(backing.retained_pages(), 0);
        erased(&left, &right);
        clean(&mut backing, allocator, memory);
        let mut backing = owner(source);
        unsafe {
            backing
                .prepare(allocator, memory, (&mut left, &mut right))
                .unwrap();
        }
        let own_accounting = allocator.accounting();
        let foreign_accounting = foreign.accounting();
        memory.reset();
        assert!(matches!(
            unsafe { backing.cleanup(&mut foreign, memory) },
            Err(zero_backing_error::frame(_))
        ));
        assert_eq!(backing.retained_pages(), 19);
        assert_eq!(backing.retained_leases(), 2);
        assert_eq!(allocator.accounting(), own_accounting);
        assert_eq!(foreign.accounting(), foreign_accounting);
        assert_eq!((memory.clears, memory.reads, memory.writes), (0, 0, 0));
        clean(&mut backing, allocator, memory);
    });
}

#[test]
fn acquired_unbound_lease_is_retained_before_bind_and_remains_cleanup_retryable() {
    exercise(|source, allocator, memory| {
        let mut backing = owner(source);
        // Exercise the reachable ownership state between successful allocation
        // and its fallible bind without inventing a lying allocator or Clone.
        // SAFETY: Exclusive private allocator-selected RAM initialization.
        let lease = unsafe {
            allocator.allocate_with(13, 1, frame_purpose::data, |range| memory.clear(range))
        }
        .unwrap();
        backing.fresh = Some(retained_lease {
            lease,
            bound: false,
        });
        backing.phase = zero_backing_phase::failed;
        assert_eq!(backing.retained_pages(), 13);
        assert_eq!(
            allocator.is_bound(&backing.fresh.as_ref().unwrap().lease),
            Ok(false)
        );
        memory.reset();
        memory.faults.clear = Some(1);
        // SAFETY: Never bound or published, but the exact live lease is retained.
        assert_eq!(
            unsafe { backing.cleanup(allocator, memory) },
            Err(zero_backing_error::frame(frame_error::clearing_failed))
        );
        assert_eq!(backing.retained_pages(), 13);
        clean(&mut backing, allocator, memory);
    });
}

#[test]
fn bound_state_mismatch_is_rejected_before_any_cleanup_effect() {
    exercise(|source, allocator, memory| {
        let mut backing = owner(source);
        let (mut left, mut right) = ([0; chunk_bytes], [0; chunk_bytes]);
        // SAFETY: Independent private fixture RAM, no publication.
        unsafe {
            backing
                .prepare(allocator, memory, (&mut left, &mut right))
                .unwrap();
        }
        allocator
            .unbind(&backing.fresh.as_ref().unwrap().lease)
            .unwrap();
        memory.reset();
        assert_eq!(
            unsafe { backing.cleanup(allocator, memory) },
            Err(zero_backing_error::binding)
        );
        assert_eq!(backing.retained_pages(), 19);
        assert_eq!(memory.clears, 0);
        assert_eq!(
            allocator.is_bound(&backing.snapshot.as_ref().unwrap().lease),
            Ok(true)
        );
        allocator
            .bind(&backing.fresh.as_ref().unwrap().lease)
            .unwrap();
        clean(&mut backing, allocator, memory);
    });
}

#[test]
fn complete_range_disjointness_rejects_aliases_and_overflow_including_untouched_storage() {
    for other in [
        physical_range::new(0x1000, page_size),
        physical_range::new(0xd000, page_size),
        physical_range::new(0, 2 * page_size),
    ] {
        assert_eq!(
            disjoint(physical_range::new(0x1000, 13 * page_size), other),
            Err(zero_backing_error::overlap)
        );
    }
    assert_eq!(
        disjoint(
            physical_range::new(0x1000, 13 * page_size),
            physical_range::new(0xe000, page_size)
        ),
        Ok(())
    );
    assert_eq!(
        disjoint(
            physical_range::new(u64::MAX, page_size),
            physical_range::new(0x1000, page_size)
        ),
        Err(zero_backing_error::backing_extent)
    );
    assert_eq!(
        disjoint(
            physical_range::new(0x1000, 0),
            physical_range::new(0x2000, page_size)
        ),
        Err(zero_backing_error::overlap)
    );
}
