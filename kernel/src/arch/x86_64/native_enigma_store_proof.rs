//! Private QEMU qualification for one fenced Enigma object. The coordinator
//! owns the disk and synthetic task lifecycles for the entire boot.

use core::{cell::Cell, fmt::Write};

use crate::{
    circle::circle_table,
    console::serial_port,
    identity::{circle_id, fixture_principal_id, task_identity},
    task::{synthetic_origin_metadata, task_binding, task_bounds, task_state, task_table},
};

use super::{
    fw_cfg::{self, firmware_ports},
    interrupts,
    native_enigma_store::{error, media, payload_capacity, snapshot, store},
    native_storage_device::{
        device, enigma_extent_start, io_counters, sector_bytes, storage_error,
    },
};

#[cfg(feature = "native_provider_activation_test")]
#[path = "native_provider_activation_proof.rs"]
mod activation;

const fixture_name: &[u8] = b"opt/anomalous-enigma-store";
const fixture_bytes: usize = 24;
const first_tag: u8 = 0x39;
const second_tag: u8 = 0xa7;

#[derive(Clone, Copy)]
#[repr(u64)]
enum phase {
    provision = 0,
    lose_observation = 1,
    cold_recovery = 2,
    corrupt_media = 3,
}

enum fixture_phase {
    storage(phase),
    #[cfg(feature = "native_provider_activation_test")]
    activation(activation::phase),
}

fn read_fixture() -> Result<(fixture_phase, [u8; 8]), &'static str> {
    if interrupts::interrupts_enabled() {
        return Err("interrupts_enabled");
    }
    // The sole BSP owns fw_cfg before publishing any tasks. The fixture
    // supplies the expected workload and phase, never authority or geometry.
    let mut ports = fw_cfg::hardware_ports;
    fw_cfg::select_file(&mut ports, fixture_bytes as u64, fixture_name)
        .map_err(|_| "fixture_file")?;
    let mut bytes = [0; fixture_bytes];
    ports.read_bytes(&mut bytes);
    if &bytes[..4] != b"ANES" || bytes[4..8] != 1u32.to_le_bytes() {
        return Err("fixture_header");
    }
    let phase = match u64::from_le_bytes(bytes[8..16].try_into().unwrap()) {
        0 => fixture_phase::storage(phase::provision),
        1 => fixture_phase::storage(phase::lose_observation),
        2 => fixture_phase::storage(phase::cold_recovery),
        3 => fixture_phase::storage(phase::corrupt_media),
        #[cfg(feature = "native_provider_activation_test")]
        4 => fixture_phase::activation(activation::phase::renew),
        #[cfg(feature = "native_provider_activation_test")]
        5 => fixture_phase::activation(activation::phase::unavailable),
        #[cfg(feature = "native_provider_activation_test")]
        6 => fixture_phase::activation(activation::phase::uncertain),
        #[cfg(feature = "native_provider_activation_test")]
        7 => fixture_phase::activation(activation::phase::recover),
        _ => return Err("fixture_phase"),
    };
    let seed: [u8; 8] = bytes[16..].try_into().unwrap();
    if seed == [0; 8] {
        return Err("fixture_seed");
    }
    Ok((phase, seed))
}

struct probe_media<'a> {
    disk: device,
    lose_second_flush: bool,
    last_counters: &'a Cell<io_counters>,
}

impl Drop for probe_media<'_> {
    fn drop(&mut self) {
        // A refused mount still reports counters. The disk owner is never
        // returned to the coordinator, and ATA cannot be reacquired this boot.
        self.last_counters.set(self.disk.counters());
    }
}

impl media for probe_media<'_> {
    fn read(
        &mut self,
        index: usize,
        destination: &mut [u8; sector_bytes],
    ) -> Result<(), storage_error> {
        media::read(&mut self.disk, index, destination)
    }

    fn write(&mut self, index: usize, source: &[u8; sector_bytes]) -> Result<(), storage_error> {
        media::write(&mut self.disk, index, source)
    }

    fn flush(&mut self) -> Result<(), storage_error> {
        media::flush(&mut self.disk)?;
        if self.lose_second_flush && self.disk.counters().flushes == 2 {
            // The marker flush completed on real QEMU ATA media. Deliberately
            // withhold its completion from the store to exercise uncertainty.
            return Err(storage_error::poll_exhausted);
        }
        Ok(())
    }
}

struct fixture_tasks {
    circles: circle_table,
    tasks: task_table,
    circle: circle_id,
}

impl fixture_tasks {
    fn new() -> Result<Self, &'static str> {
        let mut circles = circle_table::new();
        let circle = circles.create().map_err(|_| "circle_create")?;
        Ok(Self {
            circles,
            tasks: task_table::new(),
            circle,
        })
    }

    fn start(&mut self) -> Result<task_identity, &'static str> {
        // Synthetic lifecycle metadata. No user mapping, task execution, or
        // storage call is installed by this proof.
        let bounds = task_bounds::new(0x1000, 0x2000, 0x1000, 0x3000, 0x4000, 0x4000)
            .ok_or("fixture_bounds")?;
        let principal = fixture_principal_id::new(1).ok_or("fixture_principal")?;
        let binding = task_binding::new(
            self.circle,
            principal,
            synthetic_origin_metadata::machine_role_fixture,
            bounds,
        );
        let task = self
            .tasks
            .create(&mut self.circles, binding)
            .map_err(|_| "task_create")?;
        self.tasks.start(task).map_err(|_| "task_start")?;
        self.current(task)
    }

    fn current(&self, task: task_identity) -> Result<task_identity, &'static str> {
        let record = self.tasks.snapshot(task).map_err(|_| "task_identity")?;
        if record.state() != task_state::running {
            return Err("task_state");
        }
        Ok(record.identity())
    }

    fn stop(&mut self, task: task_identity) -> Result<(), &'static str> {
        self.tasks.exit(task).map_err(|_| "task_exit")?;
        self.tasks
            .destroy(&mut self.circles, task)
            .map_err(|_| "task_destroy")
    }
}

fn payload_byte(seed: [u8; 8], index: usize, tag: u8) -> u8 {
    (seed[index % seed.len()] ^ ((index.wrapping_mul(31) ^ (index >> 5)) as u8)).wrapping_add(tag)
}

fn require_payload(
    found: Result<snapshot<'_>, error>,
    generation: u64,
    seed: [u8; 8],
    tag: u8,
) -> Result<(), &'static str> {
    match found {
        Ok(snapshot::present {
            generation: actual,
            bytes,
        }) if actual == generation
            && bytes.len() == payload_capacity
            && bytes
                .iter()
                .enumerate()
                .all(|(index, byte)| *byte == payload_byte(seed, index, tag)) =>
        {
            Ok(())
        }
        _ => Err("payload_mismatch"),
    }
}

fn provision(store: &mut store<probe_media<'_>>, seed: [u8; 8]) -> Result<(), &'static str> {
    let mut tasks = fixture_tasks::new()?;
    let previous = tasks.start()?;
    let stale = store.grant_writer(previous).map_err(|_| "writer_grant")?;
    if !matches!(
        store.read(tasks.current(previous)?, stale),
        Ok(snapshot::absent)
    ) {
        return Err("initial_snapshot");
    }
    store
        .retire_writer(tasks.current(previous)?, stale)
        .map_err(|_| "writer_retire")?;
    tasks.stop(previous)?;

    let successor = tasks.start()?;
    if previous.task().slot() != successor.task().slot()
        || previous.task().generation() >= successor.task().generation()
        || tasks.current(previous).is_ok()
    {
        return Err("task_reuse");
    }
    let lease = store.grant_writer(successor).map_err(|_| "writer_grant")?;
    let bytes: [u8; payload_capacity] = core::array::from_fn(|i| payload_byte(seed, i, first_tag));
    let before = store.medium().disk.counters();
    if !matches!(
        store.commit(tasks.current(successor)?, stale, 0, &bytes),
        Err(error::stale_writer)
    ) || !matches!(
        store.commit(tasks.current(successor)?, lease, 1, &bytes),
        Err(error::conflict)
    ) || store.medium().disk.counters() != before
    {
        return Err("writer_fence");
    }

    match store.commit(tasks.current(successor)?, lease, 0, &bytes) {
        Ok(1) => {}
        Err(error::unpublished(storage_error::poll_exhausted)) => {
            return Err("initial_commit_poll_exhausted");
        }
        Err(error::outcome_unknown) => return Err("initial_commit_unknown"),
        _ => return Err("initial_commit"),
    }
    require_payload(
        store.read(tasks.current(successor)?, lease),
        1,
        seed,
        first_tag,
    )?;
    store
        .retire_writer(tasks.current(successor)?, lease)
        .map_err(|_| "writer_retire")?;
    tasks.stop(successor)
}

fn lose_observation(store: &mut store<probe_media<'_>>, seed: [u8; 8]) -> Result<(), &'static str> {
    let mut tasks = fixture_tasks::new()?;
    let task = tasks.start()?;
    let lease = store.grant_writer(task).map_err(|_| "writer_grant")?;
    require_payload(store.read(tasks.current(task)?, lease), 1, seed, first_tag)?;
    let bytes: [u8; payload_capacity] = core::array::from_fn(|i| payload_byte(seed, i, second_tag));
    if !matches!(
        store.commit(tasks.current(task)?, lease, 1, &bytes),
        Err(error::outcome_unknown)
    ) || store.medium().disk.counters().flushes != 2
        || !store.is_quarantined()
    {
        return Err("publication_outcome");
    }
    let before = store.medium().disk.counters();
    if !matches!(
        store.read(tasks.current(task)?, lease),
        Err(error::quarantined)
    ) || !matches!(
        store.commit(tasks.current(task)?, lease, 1, &bytes),
        Err(error::quarantined)
    ) || !matches!(
        store.grant_writer(tasks.current(task)?),
        Err(error::quarantined)
    ) || store.medium().disk.counters() != before
    {
        return Err("quarantine");
    }
    tasks.stop(task)
}

fn cold_recovery(store: &mut store<probe_media<'_>>, seed: [u8; 8]) -> Result<(), &'static str> {
    let mut tasks = fixture_tasks::new()?;
    let task = tasks.start()?;
    let lease = store.grant_writer(task).map_err(|_| "writer_grant")?;
    require_payload(store.read(tasks.current(task)?, lease), 2, seed, second_tag)?;
    store
        .retire_writer(tasks.current(task)?, lease)
        .map_err(|_| "writer_retire")?;
    tasks.stop(task)
}

struct receipt {
    generation: u64,
    bytes: usize,
    state: &'static str,
    stale_refused: bool,
    quarantined: bool,
}

fn open_medium(
    last_counters: &Cell<io_counters>,
    lose_second_flush: bool,
) -> Result<probe_media<'_>, &'static str> {
    // SAFETY: This proof is the terminal early-boot controller. IF is clear,
    // NMI stays masked, and the exclusive secondary ATA disk is provisioned
    // for this image by the QEMU runner.
    let mut disk = unsafe { device::acquire(enigma_extent_start) }.map_err(|_| "device_acquire")?;
    disk.identify().map_err(|_| "device_identify")?;
    last_counters.set(disk.counters());
    Ok(probe_media {
        disk,
        lose_second_flush,
        last_counters,
    })
}

fn exercise(phase: phase, seed: [u8; 8]) -> Result<(receipt, io_counters), &'static str> {
    let last_counters = Cell::new(io_counters::default());
    let medium = open_medium(&last_counters, matches!(phase, phase::lose_observation))?;
    if matches!(phase, phase::corrupt_media) {
        if !matches!(store::open(medium), Err(error::corrupt)) {
            return Err("corrupt_mount");
        }
        return Ok((
            receipt {
                generation: 0,
                bytes: 0,
                state: "corrupt_refused",
                stale_refused: false,
                quarantined: false,
            },
            last_counters.get(),
        ));
    }
    let mut store = store::open(medium).map_err(|_| "store_open")?;
    let (generation, state) = match phase {
        phase::provision => {
            provision(&mut store, seed)?;
            (1, "committed")
        }
        phase::lose_observation => {
            lose_observation(&mut store, seed)?;
            (1, "outcome_unknown")
        }
        phase::cold_recovery => {
            cold_recovery(&mut store, seed)?;
            (2, "recovered")
        }
        phase::corrupt_media => unreachable!(),
    };
    Ok((
        receipt {
            generation,
            bytes: payload_capacity,
            state,
            stale_refused: matches!(phase, phase::provision),
            quarantined: store.is_quarantined(),
        },
        store.medium().disk.counters(),
    ))
}

fn run_phase(
    serial: &mut serial_port,
    selected: fixture_phase,
    seed: [u8; 8],
) -> Result<(), &'static str> {
    match selected {
        fixture_phase::storage(phase) => {
            let (report, counters) = exercise(phase, seed)?;
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.native_enigma_store.passed","level":"info","phase":{},"generation":{},"bytes":{},"state":"{}","stale_refused":{},"quarantined":{},"writes":{},"flushes":{}}}"#,
                phase as u64,
                report.generation,
                report.bytes,
                report.state,
                report.stale_refused,
                report.quarantined,
                counters.sectors_written,
                counters.flushes,
            );
            Ok(())
        }
        #[cfg(feature = "native_provider_activation_test")]
        fixture_phase::activation(phase) => activation::run(serial, phase, seed),
    }
}

pub(super) fn run(serial: &mut serial_port) {
    match read_fixture().and_then(|(phase, seed)| run_phase(serial, phase, seed)) {
        Ok(()) => super::qemu_exit_success(),
        Err(reason) => {
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"kernel.native_enigma_store.failed","level":"fatal","reason":"{reason}"}}"#,
            );
            super::qemu_exit_failure();
        }
    }
    super::halt_forever();
}
