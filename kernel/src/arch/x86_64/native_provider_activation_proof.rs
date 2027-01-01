//! Compose the boot-local entropy grant and fenced store using synthetic
//! provider lifecycles. The early-boot controller keeps both capabilities.

use core::{cell::Cell, fmt::Write};

use super::super::{
    bounded_rdrand::erase,
    native_provider_entropy::{draw_bytes, entropy_grant, error as entropy_error},
};
use super::{
    error as storage_error, first_tag, fixture_tasks, io_counters, open_medium, payload_byte,
    payload_capacity, serial_port, snapshot, store,
};

#[derive(Clone, Copy)]
#[repr(u64)]
pub(super) enum phase {
    renew = 4,
    unavailable = 5,
    uncertain = 6,
    recover = 7,
}

impl phase {
    fn previous_generation(self) -> u64 {
        match self {
            Self::renew => 1,
            Self::unavailable | Self::uncertain => 2,
            Self::recover => 3,
        }
    }
}

struct private_bytes<const N: usize>([u8; N]);

impl<const N: usize> Drop for private_bytes<N> {
    fn drop(&mut self) {
        erase(&mut self.0);
    }
}

struct receipt {
    generation: u64,
    state: &'static str,
    activated: bool,
    stale_refused: bool,
    quarantined: bool,
}

fn exercise(selected: phase, seed: [u8; 8]) -> Result<(receipt, io_counters), &'static str> {
    let last_counters = Cell::new(io_counters::default());
    let mut store = store::open(open_medium(
        &last_counters,
        matches!(selected, phase::uncertain),
    )?)
    .map_err(|_| "activation_store_open")?;

    let mut tasks = fixture_tasks::new()?;
    let previous = if matches!(selected, phase::renew) {
        let retired = tasks.start()?;
        let grant = entropy_grant::new(tasks.current(retired)?);
        tasks.stop(retired)?;
        Some((retired, grant))
    } else {
        None
    };
    let task = tasks.start()?;
    let before = store.medium().disk.counters();
    let stale_refused = if let Some((retired, mut grant)) = previous {
        let mut output = [0xa5; draw_bytes];
        if retired.task().slot() != task.task().slot()
            || retired.task().generation() >= task.task().generation()
            || tasks.current(retired).is_ok()
            || grant.fill_once(tasks.current(task)?, &mut output) != Err(entropy_error::stale_owner)
            || output != [0xa5; draw_bytes]
        {
            return Err("activation_stale_entropy");
        }
        true
    } else {
        false
    };

    let owner = tasks.current(task)?;
    let lease = store.grant_writer(owner).map_err(|_| "activation_writer")?;
    let generation = selected.previous_generation();
    let mut proposal = private_bytes([0; payload_capacity]);
    match store.read(owner, lease) {
        Ok(snapshot::present {
            generation: found,
            bytes,
        }) if found == generation && bytes.len() == payload_capacity => {
            proposal.0.copy_from_slice(bytes);
        }
        _ => return Err("activation_previous"),
    }
    // The tail stands for opaque application state and survives every renewal.
    let start = if matches!(selected, phase::renew) {
        0
    } else {
        draw_bytes
    };
    if !proposal
        .0
        .iter()
        .enumerate()
        .skip(start)
        .all(|(index, byte)| *byte == payload_byte(seed, index, first_tag))
    {
        return Err("activation_body");
    }

    let mut fresh = private_bytes([0; draw_bytes]);
    let mut grant = entropy_grant::new(owner);
    let drawn = grant.fill_once(tasks.current(task)?, &mut fresh.0);
    if matches!(selected, phase::unavailable) {
        if drawn != Err(entropy_error::source_unavailable)
            || fresh.0 != [0; draw_bytes]
            || store.medium().disk.counters() != before
        {
            return Err("activation_source_refusal");
        }
        store
            .retire_writer(tasks.current(task)?, lease)
            .map_err(|_| "activation_retire")?;
        tasks.stop(task)?;
        return Ok((
            receipt {
                generation,
                state: "entropy_unavailable",
                activated: false,
                stale_refused,
                quarantined: false,
            },
            before,
        ));
    }
    drawn.map_err(|_| "activation_entropy")?;
    if proposal.0[..draw_bytes] == fresh.0 {
        return Err("activation_repeated_incarnation");
    }
    proposal.0[..draw_bytes].copy_from_slice(&fresh.0);

    let published = store.commit(tasks.current(task)?, lease, generation, &proposal.0);
    if matches!(selected, phase::uncertain) {
        if published != Err(storage_error::outcome_unknown) || !store.is_quarantined() {
            return Err("activation_publication_outcome");
        }
        let unchanged = store.medium().disk.counters();
        if store.read(tasks.current(task)?, lease) != Err(storage_error::quarantined)
            || store.medium().disk.counters() != unchanged
        {
            return Err("activation_quarantine");
        }
        tasks.stop(task)?;
        return Ok((
            receipt {
                generation,
                state: "outcome_unknown",
                activated: false,
                stale_refused,
                quarantined: true,
            },
            unchanged,
        ));
    }

    let committed = published.map_err(|_| "activation_commit")?;
    if committed != generation + 1
        || store.read(tasks.current(task)?, lease)
            != Ok(snapshot::present {
                generation: committed,
                bytes: &proposal.0,
            })
    {
        return Err("activation_readback");
    }
    // The controller may report activation only after verified publication.
    store
        .retire_writer(tasks.current(task)?, lease)
        .map_err(|_| "activation_retire")?;
    tasks.stop(task)?;
    Ok((
        receipt {
            generation: committed,
            state: "activated",
            activated: true,
            stale_refused,
            quarantined: false,
        },
        store.medium().disk.counters(),
    ))
}

pub(super) fn run(
    serial: &mut serial_port,
    selected: phase,
    seed: [u8; 8],
) -> Result<(), &'static str> {
    let (report, counters) = exercise(selected, seed)?;
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.native_provider_activation.passed","level":"info","phase":{},"generation":{},"state":"{}","activated":{},"stale_refused":{},"quarantined":{},"writes":{},"flushes":{}}}"#,
        selected as u64,
        report.generation,
        report.state,
        report.activated,
        report.stale_refused,
        report.quarantined,
        counters.sectors_written,
        counters.flushes,
    );
    Ok(())
}
