// Compiled as a test-only child of pdpt_graft::write so fixture admission can
// use actual owners without exposing a production constructor for their view.
extern crate std;

use super::*;
use crate::arch::x86_64::mapping_plan::{mapping_budget, mapping_request, reserved_request};
use crate::arch::x86_64::owned_source::{owned_source, source_budget, source_memory};
use crate::arch::x86_64::paging::{cache_policy, page_permissions};
use crate::arch::x86_64::runtime_mapping::{runtime_budget, runtime_plan, runtime_request};
use crate::arch::x86_64::runtime_source_mapping::retained::{
    inspect_retained_bytes, retained_byte_error, retained_byte_observation, test_source_independent,
};
use crate::arch::x86_64::runtime_source_mapping::{populate_and_verify, population_observation};
use crate::boot_omen::memory_region;
use anomalous_veil_protocol::source_mapping::source_mapping_request;
use anomalous_veil_protocol::source_mapping_execute::source_mapping_execute_request;
use anomalous_veil_protocol::source_mapping_lifetime::source_mapping_handle;
use anomalous_veil_protocol::source_read::source_binding;
use std::{vec, vec::Vec};

const page: usize = 4096;
const grant: u64 = anomalous_veil_protocol::source_read::source_grant;
const rx_epoch: u64 = 19;
const rw_epoch: u64 = 20;
const read_only: page_permissions = page_permissions {
    user: true,
    writable: false,
    executable: false,
    cache: cache_policy::write_back,
};

struct memory {
    bytes: Vec<u8>,
    reads: usize,
    writes: usize,
    clears: usize,
    table_writes: usize,
    fail_read: usize,
    fail_write: usize,
    corrupt_write: usize,
}

impl memory {
    fn new(frames: usize) -> Self {
        Self {
            bytes: vec![0xa5; frames * page],
            reads: 0,
            writes: 0,
            clears: 0,
            table_writes: 0,
            fail_read: 0,
            fail_write: 0,
            corrupt_write: 0,
        }
    }

    fn bounds(&self, range: physical_range) -> Option<core::ops::Range<usize>> {
        let start = usize::try_from(range.base).ok()?;
        let end = usize::try_from(range.end()?).ok()?;
        (start < end && end <= self.bytes.len()).then_some(start..end)
    }

    fn word(&self, table: u64, index: usize) -> Option<core::ops::Range<usize>> {
        if !table.is_multiple_of(page as u64) || index >= 512 {
            return None;
        }
        self.bounds(physical_range::new(table.checked_add(index as u64 * 8)?, 8))
    }

    fn clear(&mut self, range: physical_range) -> bool {
        self.clears += 1;
        let Some(bounds) = self.bounds(range) else {
            return false;
        };
        self.bytes[bounds].fill(0);
        true
    }

    fn effects(&self) -> (usize, usize, usize) {
        (self.writes, self.clears, self.table_writes)
    }
}

// SAFETY: Every physical address is a checked offset in isolated model RAM.
// No actual CR3 selection, instruction execution or TLB invalidation occurs.
unsafe impl mapping_memory for memory {
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
        self.clear(range)
    }
    unsafe fn read_entry(&mut self, table: u64, index: usize) -> Option<u64> {
        Some(u64::from_le_bytes(
            self.bytes[self.word(table, index)?].try_into().ok()?,
        ))
    }
    unsafe fn write_entry(&mut self, table: u64, index: usize, value: u64) -> bool {
        self.table_writes += 1;
        let Some(bounds) = self.word(table, index) else {
            return false;
        };
        self.bytes[bounds].copy_from_slice(&value.to_le_bytes());
        true
    }
    fn active_root(&self) -> u64 {
        self.bytes.len() as u64
    }
}

// SAFETY: The same bounded model provides source access. Injected read failure
// copies a prefix before returning false, exercising mandatory scratch discard.
unsafe impl source_memory for memory {
    unsafe fn clear_and_verify(&mut self, range: physical_range) -> bool {
        self.clear(range)
    }
    unsafe fn write(&mut self, range: physical_range, source: &[u8]) -> bool {
        self.writes += 1;
        let Some(bounds) = self.bounds(range) else {
            return false;
        };
        if bounds.len() != source.len() {
            return false;
        }
        if self.writes == self.fail_write {
            let count = source.len().div_ceil(2);
            self.bytes[bounds.start..bounds.start + count].copy_from_slice(&source[..count]);
            return false;
        }
        self.bytes[bounds.clone()].copy_from_slice(source);
        if self.writes == self.corrupt_write {
            self.bytes[bounds.end - 1] ^= 1;
        }
        true
    }
    unsafe fn read(&mut self, range: physical_range, destination: &mut [u8]) -> bool {
        self.reads += 1;
        let Some(bounds) = self.bounds(range) else {
            return false;
        };
        if bounds.len() != destination.len() {
            return false;
        }
        if self.reads == self.fail_read {
            let count = destination.len().div_ceil(2);
            destination[..count].copy_from_slice(&self.bytes[bounds.start..bounds.start + count]);
            return false;
        }
        destination.copy_from_slice(&self.bytes[bounds]);
        true
    }
}

#[derive(Clone, Copy)]
struct geometry {
    length: usize,
    virtual_pages: u64,
    rx_first: u64,
    rx_pages: u64,
    rw_first: u64,
    rw_pages: u64,
}

const small: geometry = geometry {
    length: 9 * page + 17,
    virtual_pages: 12,
    rx_first: 1,
    rx_pages: 2,
    rw_first: 5,
    rw_pages: 2,
};
const observed: geometry = geometry {
    length: 2_190_608,
    virtual_pages: 545,
    rx_first: 40,
    rx_pages: 408,
    rw_first: 526,
    rw_pages: 6,
};

fn owner(base: u64, pages: u64, tail: u64) -> staged_mapping {
    let tail = [reserved_request {
        virtual_address: base + pages * page as u64,
        page_count: tail,
    }];
    staged_mapping::new(
        mapping_plan::new(
            &[mapping_request {
                virtual_address: base,
                page_count: pages,
                permissions: read_only,
            }],
            if tail[0].page_count == 0 { &[] } else { &tail },
            mapping_budget {
                data_pages: pages,
                table_frames: 32,
            },
        )
        .unwrap(),
    )
}

fn byte(offset: usize) -> u8 {
    ((offset.wrapping_mul(37) ^ (offset >> 7)) & 255) as u8
}
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3)
    })
}

fn source(
    allocator: &mut frame_allocator<'_>,
    memory: &mut memory,
    length: usize,
    source_grant: u64,
) -> owned_source {
    // SAFETY: Fixture is the only provisioner; genuine source lease and all RAM
    // remain retained until its final cleanup in this same allocator.
    unsafe {
        let mut source = owned_source::new_provisioned(
            source_grant,
            length as u64,
            source_budget {
                max_bytes: length as u64,
                max_pages: length.div_ceil(page),
            },
        )
        .unwrap();
        source.allocate(allocator, memory).unwrap();
        let mut chunk = [0; page];
        for offset in (0..length).step_by(page) {
            let count = (length - offset).min(page);
            for (index, value) in chunk[..count].iter_mut().enumerate() {
                *value = byte(offset + index);
            }
            source
                .append_provisioned(source_grant, offset as u64, &chunk[..count], memory)
                .unwrap();
        }
        source.seal_provisioned(source_grant).unwrap();
        source
    }
}

struct fixture {
    caller: staged_mapping,
    candidate: staged_mapping,
    source: owned_source,
    graft: pdpt_graft,
    retained: source_mapping_retained_context,
    write: source_mapping_write_request,
    geometry: geometry,
}

fn exercise(
    geometry: geometry,
    run: impl FnOnce(&mut fixture, &mut frame_allocator<'_>, &mut memory),
) {
    let frames = geometry.length.div_ceil(page) * 2 + 64;
    let mut ledger = vec![0; frames];
    let mut allocator = frame_allocator::initialize(
        &mut ledger,
        &[memory_region {
            base: 0,
            length: frames as u64 * page as u64,
            kind: 1,
            attributes: 1,
        }],
        &[physical_range::new(0, page as u64)],
    )
    .unwrap();
    let initial = allocator.accounting();
    let mut memory = memory::new(frames);
    let mut caller = staged_mapping::new(
        mapping_plan::new(
            &[
                mapping_request {
                    virtual_address: 0x400000,
                    page_count: 2,
                    permissions: read_only,
                },
                mapping_request {
                    virtual_address: 0x800000,
                    page_count: 1,
                    permissions: read_only,
                },
            ],
            &[],
            mapping_budget {
                data_pages: 3,
                table_frames: 32,
            },
        )
        .unwrap(),
    );
    let source = source(&mut allocator, &mut memory, geometry.length, grant);
    let pages = geometry.length.div_ceil(page) as u64;
    let mut candidate = owner(window_base, pages, geometry.virtual_pages - pages);
    // SAFETY: Genuine independent allocations in private simulated RAM; every
    // externally authenticated source/scheduler/quiescence fact is asserted by
    // this fixture only, never claimed as hardware or sealed-owner evidence.
    unsafe {
        caller.build(&mut allocator, &mut memory).unwrap();
        caller.hardware_used = true;
        candidate.build(&mut allocator, &mut memory).unwrap();
        let plan = runtime_plan::new(
            caller.plan(),
            runtime_request {
                virtual_address: window_base,
                byte_length: geometry.virtual_pages * page as u64,
                populated_byte_length: geometry.length as u64,
                permissions: read_only,
            },
            runtime_budget {
                virtual_pages: 1024,
                data_pages: 1024,
                table_frames: 32,
            },
        )
        .unwrap();
        let mut population = population_observation::default();
        assert!(populate_and_verify(
            &candidate,
            &source.reader().unwrap(),
            plan.geometry(),
            &mut memory,
            &mut [0; page],
            &mut [0; page],
            &mut population
        ));
        let binding =
            source_binding::new(grant, geometry.length as u64, population.source_fnv64).unwrap();
        let creation = source_mapping_request::decode(
            11,
            binding,
            [
                11,
                grant,
                window_base,
                geometry.virtual_pages * page as u64,
                geometry.length as u64,
                1,
            ],
        )
        .unwrap();
        let retained = source_mapping_retained_context::new(
            creation,
            binding,
            source_mapping_handle::new(1, 3).unwrap(),
        )
        .unwrap();
        let execute = source_mapping_execute_request::decode(
            12,
            binding,
            retained,
            [
                12,
                1,
                3,
                grant,
                geometry.length as u64,
                binding.fnv64(),
                window_base + geometry.rx_first * page as u64,
                geometry.rx_pages * page as u64,
                geometry.rx_first * page as u64,
                5,
                0,
                0,
            ],
        )
        .unwrap();
        let write = source_mapping_write_request::decode(
            14,
            binding,
            retained,
            execute,
            [
                14,
                1,
                3,
                grant,
                geometry.length as u64,
                binding.fnv64(),
                window_base + geometry.rw_first * page as u64,
                geometry.rw_pages * page as u64,
                geometry.rw_first * page as u64,
                3,
                0,
                0,
            ],
        )
        .unwrap();
        let mut graft = pdpt_graft::prepare(
            &caller,
            &candidate,
            plan.geometry().end(),
            &allocator,
            &mut memory,
        )
        .unwrap();
        graft
            .publish(&caller, &candidate, &allocator, &mut memory)
            .unwrap();
        graft
            .admit_hardware_use(&caller, &candidate, &allocator, &mut memory)
            .unwrap();
        graft
            .begin_execute(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                retained,
                execute,
                rx_epoch,
            )
            .unwrap();
        graft
            .execute_detach(&caller, &candidate, &allocator, &mut memory, rx_epoch)
            .unwrap();
        graft
            .confirm_execute_detach_invalidation(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                rx_epoch,
            )
            .unwrap();
        for _ in 0..geometry.rx_pages {
            graft
                .execute_next_leaf(&caller, &candidate, &allocator, &mut memory, rx_epoch)
                .unwrap();
        }
        graft
            .publish_execute(&caller, &candidate, &allocator, &mut memory, rx_epoch)
            .unwrap();
        graft
            .confirm_execute_publish_invalidation(
                &caller,
                &candidate,
                &allocator,
                &mut memory,
                rx_epoch,
            )
            .unwrap();
        graft
            .commit_execute_use(&caller, &candidate, &mut memory, rx_epoch)
            .unwrap();
        let owned = allocator.accounting();
        let mut fixture = fixture {
            caller,
            candidate,
            source,
            graft,
            retained,
            write,
            geometry,
        };
        run(&mut fixture, &mut allocator, &mut memory);
        assert_eq!(allocator.accounting(), owned);
        if fixture.graft.phase() != graft_phase::withdrawn {
            fixture
                .graft
                .detach(&fixture.caller, &fixture.candidate, &mut memory)
                .unwrap();
            fixture
                .graft
                .confirm_invalidation(&fixture.caller, &fixture.candidate, &mut memory)
                .unwrap();
        }
        fixture
            .candidate
            .cleanup(&mut allocator, &mut memory)
            .unwrap();
        fixture.caller.cleanup(&mut allocator, &mut memory).unwrap();
        fixture.source.cleanup(&mut allocator, &mut memory).unwrap();
    }
    assert_eq!(allocator.accounting(), initial);
}

impl fixture {
    fn inspect(
        &self,
        allocator: &frame_allocator<'_>,
        memory: &mut memory,
    ) -> Result<retained_byte_observation, retained_byte_error> {
        self.inspect_source(allocator, memory, &self.source)
    }

    fn inspect_source(
        &self,
        allocator: &frame_allocator<'_>,
        memory: &mut memory,
        source: &owned_source,
    ) -> Result<retained_byte_observation, retained_byte_error> {
        let effects = memory.effects();
        let mut first = [0xa5; page];
        let mut second = [0x5a; page];
        let mut observation = retained_byte_observation {
            source_bytes: 1,
            source_fnv64: 2,
            destination_fnv64: 3,
            immutable_bytes: 4,
            mutable_bytes: 5,
            zero_bytes: 6,
            ..retained_byte_observation::default()
        };
        // SAFETY: All retained owners, genuine source and inactive roots belong
        // to this isolated fixture; no alias or allocator mutation intervenes.
        let result = unsafe {
            let view = self
                .graft
                .verify_retained_content(&self.caller, &self.candidate, allocator, memory)
                .unwrap();
            inspect_retained_bytes(
                view,
                &source.reader().unwrap(),
                memory,
                (&mut first, &mut second),
                &mut observation,
            )
        };
        assert_eq!(first, [0; page]);
        assert_eq!(second, [0; page]);
        assert_eq!(memory.effects(), effects);
        if result.is_err() {
            assert_eq!(observation, retained_byte_observation::default());
        }
        result.map(|()| observation)
    }

    fn ready(&mut self, allocator: &frame_allocator<'_>, memory: &mut memory) {
        assert_eq!(self.inspect(allocator, memory).unwrap().mutable_bytes, 0);
        // SAFETY: Simulated consumers stay revoked through all stores and both
        // modeled invalidations. Strict bytes are inspected again at readiness.
        unsafe {
            self.graft
                .begin_write(
                    &self.caller,
                    &self.candidate,
                    allocator,
                    memory,
                    self.retained,
                    self.write,
                    rw_epoch,
                )
                .unwrap();
            self.graft
                .write_detach(&self.caller, &self.candidate, allocator, memory, rw_epoch)
                .unwrap();
            self.graft
                .confirm_write_detach_invalidation(
                    &self.caller,
                    &self.candidate,
                    allocator,
                    memory,
                    rw_epoch,
                )
                .unwrap();
            if self.write.source_offset() != self.write.destination_offset() {
                self.graft
                    .populate_write_source(
                        &self.caller,
                        &self.candidate,
                        allocator,
                        memory,
                        &self.source.reader().unwrap(),
                        (&mut [0; page], &mut [0; page]),
                        rw_epoch,
                    )
                    .unwrap();
            }
            for _ in 0..self.geometry.rw_pages {
                self.graft
                    .write_next_leaf(&self.caller, &self.candidate, allocator, memory, rw_epoch)
                    .unwrap();
            }
            self.graft
                .publish_write(&self.caller, &self.candidate, allocator, memory, rw_epoch)
                .unwrap();
            self.graft
                .confirm_write_publish_invalidation(
                    &self.caller,
                    &self.candidate,
                    allocator,
                    memory,
                    rw_epoch,
                )
                .unwrap();
        }
        assert_eq!(self.inspect(allocator, memory).unwrap().mutable_bytes, 0);
    }

    fn admit(&mut self, allocator: &frame_allocator<'_>, memory: &mut memory) {
        self.ready(allocator, memory);
        // SAFETY: The host fixture asserts completion of its simulated scheduler
        // and exact frame commit after the strict ready-byte check. This tests
        // adapter behavior, not a genuine hardware/scheduler authority path.
        unsafe {
            self.graft
                .commit_write_use(&self.caller, &self.candidate, memory, rw_epoch)
        }
        .unwrap();
    }

    fn destination(&self) -> usize {
        self.candidate.data_range(0).unwrap().base as usize
    }
    fn source_address(&self) -> usize {
        self.source.retained_range().unwrap().base as usize
    }
}

#[test]
fn retained_bytes_remain_strict_before_write_and_at_ready_despite_writable_leaves() {
    exercise(small, |fixture, allocator, memory| {
        let expected = fixture.retained.binding().fnv64();
        let result = fixture.inspect(allocator, memory).unwrap();
        assert_eq!(result.source_bytes, small.length as u64);
        assert_eq!(result.immutable_bytes, small.length as u64);
        assert_eq!(result.mutable_bytes, 0);
        assert_eq!(result.source_fnv64, expected);
        assert_eq!(result.destination_fnv64, expected);
        assert_eq!(result.zero_bytes, (page - 17) as u64);
        let address = fixture.destination() + small.rw_first as usize * page;
        memory.bytes[address] ^= 1;
        assert_eq!(
            fixture.inspect(allocator, memory),
            Err(retained_byte_error::immutable_destination_changed)
        );
        memory.bytes[address] ^= 1;
        fixture.ready(allocator, memory);
        memory.bytes[address] ^= 1;
        assert_eq!(
            fixture.inspect(allocator, memory),
            Err(retained_byte_error::immutable_destination_changed)
        );
        memory.bytes[address] ^= 1;
    });
}

#[test]
fn retained_actual_six_page_mutation_preserves_complete_source_and_immutable_counts() {
    exercise(observed, |fixture, allocator, memory| {
        fixture.admit(allocator, memory);
        let destination = fixture.destination();
        let source = fixture.source_address();
        let original = memory.bytes[source..source + observed.length].to_vec();
        for index in observed.rw_first..observed.rw_first + observed.rw_pages {
            memory.bytes[destination + index as usize * page] ^= 0x5a;
            memory.bytes[destination + (index as usize + 1) * page - 1] ^= 0xa5;
        }
        let result = fixture.inspect(allocator, memory).unwrap();
        assert_eq!(result.source_bytes, observed.length as u64);
        assert_eq!(result.mutable_bytes, 6 * page as u64);
        assert_eq!(
            result.immutable_bytes,
            observed.length as u64 - 6 * page as u64
        );
        assert_eq!(result.source_fnv64, fixture.retained.binding().fnv64());
        assert_eq!(
            result.destination_fnv64,
            hash(&memory.bytes[destination..destination + observed.length])
        );
        assert_ne!(result.source_fnv64, result.destination_fnv64);
        assert_eq!(memory.bytes[source..source + observed.length], original);
        // SAFETY: All simulated consumers are withdrawn before terminal state.
        unsafe {
            fixture
                .graft
                .detach(&fixture.caller, &fixture.candidate, memory)
        }
        .unwrap();
        assert_eq!(fixture.inspect(allocator, memory), Ok(result));
        unsafe {
            fixture
                .graft
                .confirm_invalidation(&fixture.caller, &fixture.candidate, memory)
        }
        .unwrap();
        assert_eq!(fixture.inspect(allocator, memory), Ok(result));
    });
}

#[test]
fn retained_source_never_inherits_destination_mutability_and_shared_corruption_fails_digest() {
    exercise(small, |fixture, allocator, memory| {
        fixture.admit(allocator, memory);
        let source = fixture.source_address();
        let destination = fixture.destination();
        let mutable = small.rw_first as usize * page;
        memory.bytes[source + mutable] ^= 1;
        assert_eq!(
            fixture.inspect(allocator, memory),
            Err(retained_byte_error::source_changed)
        );
        memory.bytes[source + mutable] ^= 1;
        // Corrupting both corresponding immutable bytes cannot evade the full
        // sealed-source digest merely by preserving their mutual equality.
        memory.bytes[source] ^= 1;
        memory.bytes[destination] ^= 1;
        assert_eq!(
            fixture.inspect(allocator, memory),
            Err(retained_byte_error::source_changed)
        );
        memory.bytes[source] ^= 1;
        memory.bytes[destination] ^= 1;
        assert!(fixture.inspect(allocator, memory).is_ok());
    });
}

#[test]
fn retained_mutable_edges_do_not_exempt_rx_ro_last_logical_byte_or_zero_slack() {
    exercise(small, |fixture, allocator, memory| {
        fixture.admit(allocator, memory);
        let destination = fixture.destination();
        for offset in [
            0,
            small.rx_first as usize * page,
            small.rw_first as usize * page - 1,
            (small.rw_first + small.rw_pages) as usize * page,
            small.length - 1,
        ] {
            memory.bytes[destination + offset] ^= 1;
            assert_eq!(
                fixture.inspect(allocator, memory),
                Err(retained_byte_error::immutable_destination_changed)
            );
            memory.bytes[destination + offset] ^= 1;
        }
        for offset in [small.length, small.length.div_ceil(page) * page - 1] {
            memory.bytes[destination + offset] = 1;
            assert_eq!(
                fixture.inspect(allocator, memory),
                Err(retained_byte_error::slack_nonzero)
            );
            memory.bytes[destination + offset] = 0;
        }
        // Content failure remains distinct from sound topology reclamation.
        memory.bytes[destination] ^= 1;
        assert_eq!(
            fixture.inspect(allocator, memory),
            Err(retained_byte_error::immutable_destination_changed)
        );
        unsafe {
            fixture
                .graft
                .detach(&fixture.caller, &fixture.candidate, memory)
                .unwrap();
            fixture
                .graft
                .confirm_invalidation(&fixture.caller, &fixture.candidate, memory)
                .unwrap();
        }
        assert_eq!(
            fixture.inspect(allocator, memory),
            Err(retained_byte_error::immutable_destination_changed)
        );
    });
}

#[test]
fn retained_every_source_destination_and_slack_read_failure_discards_partial_scratch() {
    exercise(small, |fixture, allocator, memory| {
        fixture.admit(allocator, memory);
        let reads = small.length.div_ceil(page) * 2 + 1;
        for position in 1..=reads {
            memory.fail_read = memory.reads + position;
            let expected = if position % 2 == 1 && position != reads {
                retained_byte_error::source_read
            } else {
                retained_byte_error::destination_read
            };
            assert_eq!(fixture.inspect(allocator, memory), Err(expected));
            memory.fail_read = 0;
        }
        assert!(fixture.inspect(allocator, memory).is_ok());
    });
}

#[test]
fn retained_wrong_source_identity_fails_before_reads_and_wipes_scratch() {
    exercise(small, |fixture, allocator, memory| {
        for (length, source_grant) in [(small.length - 1, grant), (small.length, grant + 1)] {
            let mut other = source(allocator, memory, length, source_grant);
            let reads = memory.reads;
            assert_eq!(
                fixture.inspect_source(allocator, memory, &other),
                Err(retained_byte_error::source_binding)
            );
            assert_eq!(memory.reads, reads);
            // SAFETY: The alternate reader borrow ended; no consumer exists.
            unsafe { other.cleanup(allocator, memory) }.unwrap();
        }
    });
}

#[test]
fn retained_source_independence_covers_both_owners_entire_table_and_data_allocations() {
    exercise(small, |fixture, _, _| {
        let source = fixture.source.retained_range().unwrap();
        for owner in [&fixture.caller, &fixture.candidate] {
            assert_eq!(test_source_independent(source, owner), Ok(()));
            let mut ranges = vec![owner.table_range().unwrap()];
            ranges.extend(
                owner
                    .plan()
                    .regions()
                    .enumerate()
                    .map(|(index, _)| owner.data_range(index).unwrap()),
            );
            for range in ranges {
                for address in [range.base, range.end().unwrap() - page as u64] {
                    assert_eq!(
                        test_source_independent(physical_range::new(address, page as u64), owner),
                        Err(retained_byte_error::source_independence)
                    );
                }
            }
        }
    });
}

impl fixture {
    fn shifted_source(&mut self, first: u64) {
        let mut words = self.write.words();
        words[8] = first * page as u64;
        self.write = source_mapping_write_request::decode(
            self.write.sequence(),
            self.retained.binding(),
            self.retained,
            self.write.previous_execute(),
            words,
        )
        .unwrap();
        assert_ne!(self.write.source_offset(), self.write.destination_offset());
    }

    fn detach_shifted(&mut self, allocator: &frame_allocator<'_>, memory: &mut memory) {
        // SAFETY: The fixture owns all simulated mappings and keeps every
        // consumer revoked; invalidation is modeled, never claimed as hardware.
        unsafe {
            self.graft
                .begin_write(
                    &self.caller,
                    &self.candidate,
                    allocator,
                    memory,
                    self.retained,
                    self.write,
                    rw_epoch,
                )
                .unwrap();
            self.graft
                .write_detach(&self.caller, &self.candidate, allocator, memory, rw_epoch)
                .unwrap();
            self.graft
                .confirm_write_detach_invalidation(
                    &self.caller,
                    &self.candidate,
                    allocator,
                    memory,
                    rw_epoch,
                )
                .unwrap();
        }
    }

    fn populate_shifted(
        &mut self,
        allocator: &frame_allocator<'_>,
        memory: &mut memory,
        epoch: u64,
    ) -> Result<(), graft_error> {
        let mut first = [0; page];
        let mut second = [0; page];
        // SAFETY: Genuine retained source and independent allocations belong to
        // this single-threaded fixture; both roots remain inactive throughout.
        let result = unsafe {
            self.graft.populate_write_source(
                &self.caller,
                &self.candidate,
                allocator,
                memory,
                &self.source.reader().unwrap(),
                (&mut first, &mut second),
                epoch,
            )
        };
        assert_eq!(first, [0; page]);
        assert_eq!(second, [0; page]);
        result
    }
}

#[test]
fn shifted_six_page_copy_preserves_pristine_source_rx_ro_and_retirement() {
    let pinned = geometry {
        length: 2_129_424,
        virtual_pages: 531,
        rx_first: 40,
        rx_pages: 393,
        rw_first: 512,
        rw_pages: 6,
    };
    exercise(pinned, |fixture, allocator, memory| {
        fixture.shifted_source(511);
        let source = fixture.source_address();
        let destination = fixture.destination();
        let original = memory.bytes[source..source + pinned.length].to_vec();
        let mut expected = original.clone();
        expected[512 * page..518 * page].copy_from_slice(&original[511 * page..517 * page]);
        assert_ne!(expected, original);
        fixture.ready(allocator, memory);
        let observation = fixture.inspect(allocator, memory).unwrap();
        assert_eq!(memory.bytes[source..source + pinned.length], original);
        assert_eq!(
            memory.bytes[destination..destination + pinned.length],
            expected
        );
        assert_eq!(observation.source_fnv64, hash(&original));
        assert_eq!(observation.destination_fnv64, hash(&expected));
        assert_eq!(observation.initialized_bytes, 6 * page as u64);
        assert_eq!(
            observation.initialized_source_fnv64,
            hash(&original[511 * page..517 * page])
        );
        assert_eq!(
            observation.initialized_destination_fnv64,
            observation.initialized_source_fnv64
        );
        assert_eq!(observation.mutable_bytes, 0);
        // No pre-admission byte can diverge, even inside the requested RW span.
        memory.bytes[destination + 512 * page] ^= 1;
        assert_eq!(
            fixture.inspect(allocator, memory),
            Err(retained_byte_error::immutable_destination_changed)
        );
        memory.bytes[destination + 512 * page] ^= 1;
        // SAFETY: The fixture models exact sealed reply/frame commit only after
        // the complete shifted image has been independently inspected.
        unsafe {
            fixture
                .graft
                .commit_write_use(&fixture.caller, &fixture.candidate, memory, rw_epoch)
        }
        .unwrap();
        memory.bytes[destination + 517 * page + 17] ^= 0x5a;
        let after = fixture.inspect(allocator, memory).unwrap();
        assert_eq!(after.mutable_bytes, 6 * page as u64);
        assert_eq!(
            after.immutable_bytes,
            pinned.length as u64 - 6 * page as u64
        );
        assert_eq!(
            after.initialized_source_fnv64,
            observation.initialized_source_fnv64
        );
        assert_ne!(
            after.initialized_destination_fnv64,
            after.initialized_source_fnv64
        );
        // The source's first page is outside the mutable destination interval.
        for offset in [511 * page, 518 * page, 40 * page, pinned.length - 1] {
            memory.bytes[destination + offset] ^= 1;
            assert_eq!(
                fixture.inspect(allocator, memory),
                Err(retained_byte_error::immutable_destination_changed)
            );
            memory.bytes[destination + offset] ^= 1;
        }
        assert_eq!(memory.bytes[source..source + pinned.length], original);
        // Generic exercise teardown verifies withdrawal, scrubbing and exact
        // allocator restoration for this changed private backing.
    });
}

#[test]
fn shifted_copy_from_source_rx_page_does_not_mutate_executable_destination() {
    exercise(small, |fixture, allocator, memory| {
        fixture.shifted_source(small.rx_first);
        let destination = fixture.destination();
        let source = fixture.source_address();
        let original = memory.bytes[source..source + small.length].to_vec();
        fixture.admit(allocator, memory);
        assert_eq!(
            &memory.bytes[destination + page..destination + 3 * page],
            &original[page..3 * page]
        );
        assert_eq!(
            &memory.bytes[destination + 5 * page..destination + 7 * page],
            &original[page..3 * page]
        );
        assert_eq!(&memory.bytes[source..source + small.length], &original);
    });
}

#[test]
fn shifted_population_requires_detached_epoch_and_blocks_leaf_before_verified_copy() {
    exercise(small, |fixture, allocator, memory| {
        fixture.shifted_source(4);
        let before = memory.bytes.clone();
        let effects = memory.effects();
        assert_eq!(
            fixture.populate_shifted(allocator, memory, rw_epoch),
            Err(graft_error::invalid_state)
        );
        assert_eq!(memory.bytes, before);
        assert_eq!(memory.effects(), effects);
        fixture.detach_shifted(allocator, memory);
        let before = memory.bytes.clone();
        let effects = memory.effects();
        assert_eq!(
            fixture.populate_shifted(allocator, memory, rw_epoch + 1),
            Err(graft_error::invalid_state)
        );
        assert_eq!(
            unsafe {
                fixture.graft.write_next_leaf(
                    &fixture.caller,
                    &fixture.candidate,
                    allocator,
                    memory,
                    rw_epoch,
                )
            },
            Err(graft_error::invalid_state)
        );
        assert_eq!(memory.bytes, before);
        assert_eq!(memory.effects(), effects);
        fixture
            .populate_shifted(allocator, memory, rw_epoch)
            .unwrap();
        let before = memory.bytes.clone();
        let effects = memory.effects();
        assert_eq!(
            fixture.populate_shifted(allocator, memory, rw_epoch),
            Err(graft_error::invalid_state)
        );
        assert_eq!(memory.bytes, before);
        assert_eq!(memory.effects(), effects);
    });
}

#[test]
fn shifted_preflight_corruption_rejects_before_any_data_or_permission_write() {
    for source_corruption in [false, true] {
        exercise(small, |fixture, allocator, memory| {
            fixture.shifted_source(4);
            fixture.detach_shifted(allocator, memory);
            let address = if source_corruption {
                fixture.source_address()
            } else {
                fixture.destination()
            };
            memory.bytes[address] ^= 1;
            let before = memory.bytes.clone();
            let effects = memory.effects();
            assert_eq!(
                fixture.populate_shifted(allocator, memory, rw_epoch),
                Err(graft_error::replacement_unknown)
            );
            assert_eq!(memory.bytes, before);
            assert_eq!(memory.effects(), effects);
            assert_eq!(fixture.graft.phase(), graft_phase::write_uncertain);
            assert!(!fixture.graft.write.as_ref().unwrap().populated);
            // Cleanup uses sound retained topology, independent of corrupt data.
        });
    }
}

#[test]
fn shifted_copy_partial_write_or_bad_readback_never_admits_and_cleanup_restores_owners() {
    for corrupt in [false, true] {
        exercise(small, |fixture, allocator, memory| {
            fixture.shifted_source(4);
            fixture.detach_shifted(allocator, memory);
            let source = fixture.source_address();
            let original = memory.bytes[source..source + small.length].to_vec();
            let destination = fixture.destination();
            let before = memory.bytes[destination..destination + small.length].to_vec();
            let tables = memory.table_writes;
            if corrupt {
                memory.corrupt_write = memory.writes + 1;
            } else {
                memory.fail_write = memory.writes + 1;
            }
            assert_eq!(
                fixture.populate_shifted(allocator, memory, rw_epoch),
                Err(graft_error::replacement_unknown)
            );
            assert_eq!(fixture.graft.phase(), graft_phase::write_uncertain);
            assert!(!fixture.graft.write.as_ref().unwrap().populated);
            assert!(!fixture.graft.write.as_ref().unwrap().admitted);
            assert_eq!(memory.table_writes, tables);
            assert_eq!(&memory.bytes[source..source + small.length], &original);
            assert_ne!(
                &memory.bytes[destination..destination + small.length],
                &before
            );
            assert_eq!(
                &memory.bytes[destination..destination + 5 * page],
                &before[..5 * page]
            );
            assert_eq!(
                &memory.bytes[destination + 6 * page..destination + small.length],
                &before[6 * page..]
            );
            assert_eq!(
                unsafe {
                    fixture.graft.write_next_leaf(
                        &fixture.caller,
                        &fixture.candidate,
                        allocator,
                        memory,
                        rw_epoch,
                    )
                },
                Err(graft_error::invalid_state)
            );
            // exercise() withdraws the uncertain graft and scrubs every lease;
            // source and destination data correctness is not reclamation authority.
        });
    }
}

#[test]
fn shifted_copy_each_population_read_failure_quarantines_without_source_drift() {
    // Small fixture: 10 source + 10 destination + 1 zero-slack preflight reads,
    // then source/readback for each of the two replacement pages.
    for fail_at in 22..=25 {
        exercise(small, |fixture, allocator, memory| {
            fixture.shifted_source(4);
            fixture.detach_shifted(allocator, memory);
            let source = fixture.source_address();
            let original = memory.bytes[source..source + small.length].to_vec();
            let table_writes = memory.table_writes;
            memory.fail_read = memory.reads + fail_at;
            assert_eq!(
                fixture.populate_shifted(allocator, memory, rw_epoch),
                Err(graft_error::replacement_unknown)
            );
            assert_eq!(fixture.graft.phase(), graft_phase::write_uncertain);
            assert!(!fixture.graft.write.as_ref().unwrap().populated);
            assert_eq!(memory.table_writes, table_writes);
            assert_eq!(&memory.bytes[source..source + small.length], &original);
        });
    }
}
