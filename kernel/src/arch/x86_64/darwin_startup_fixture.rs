//! Pinned three-file Darwin application with dependency-first startup (ADR 0277).
//! The adapter resolves the graph. Only this controller grants mappings.
#![forbid(unsafe_code)]
// The discovery profile shares the library identities and resolves its own client.
#![cfg_attr(feature = "darwin_discovery_test", allow(dead_code))]

use super::darwin_application_fixture::{entry_rip, pagezero_limit};
use super::darwin_mapping::darwin_stack_top;
use super::mapping_plan::mapping_plan;
use super::user_entry_plan::{user_entry_error, user_entry_plan};
use crate::task::{executable_interval, executable_interval_set};
use anomalous_macho_adapter::{
    darwin_link::symbol,
    darwin_startup::{self, startup_plan},
};
use sha2::{Digest, Sha256};

pub(super) const library_base: u64 = pagezero_limit + 0x3000;
pub(super) const reply_base: u64 = pagezero_limit + 0x6000;
pub(super) const got: u64 = pagezero_limit + 0x1000;
pub(super) const library_got: u64 = library_base + 0x1000;
pub(super) const rebase_slot: u64 = reply_base + 0x1000;

pub(super) const fixture_size: usize = 8568;
const client_digest: [u8; 32] = [
    0x9d, 0x56, 0x9c, 0xe0, 0xdb, 0x62, 0xb7, 0xd0, 0x9e, 0xb5, 0x9d, 0xfe, 0x0e, 0x53, 0x5d, 0xd6,
    0x25, 0x22, 0xae, 0x73, 0xa3, 0x6b, 0xe4, 0x97, 0x10, 0x21, 0x66, 0xde, 0xb8, 0x74, 0x52, 0x02,
];
pub(super) const library_size: usize = 8632;
pub(super) const library_digest: [u8; 32] = [
    0x28, 0x86, 0x91, 0xab, 0x88, 0xd0, 0x38, 0xf5, 0xae, 0x2f, 0x31, 0x9d, 0x44, 0x5d, 0x89, 0x48,
    0x74, 0xe6, 0x3e, 0x4f, 0xe6, 0xa9, 0x13, 0x11, 0x22, 0x5b, 0xdd, 0x07, 0xb5, 0xc2, 0xfe, 0x2e,
];
pub(super) const reply_size: usize = 8584;
pub(super) const reply_digest: [u8; 32] = [
    0xf8, 0x53, 0x4e, 0x61, 0x56, 0x3c, 0x52, 0xdb, 0x10, 0xe1, 0xbd, 0x27, 0xbf, 0x3f, 0x59, 0x4c,
    0xde, 0x54, 0x84, 0xa8, 0x02, 0x1a, 0x4a, 0xc8, 0x2f, 0x0f, 0xe3, 0x8d, 0xca, 0x19, 0x12, 0x2c,
];

pub(super) fn admission(plan: &mapping_plan) -> Result<user_entry_plan, user_entry_error> {
    // Contiguous client text and stubs. Split the bindings stub from
    // its text, and exclude the padding before the Ny function in reply.
    let intervals = executable_interval_set::new(
        &[
            (0x3f8, 0x4de),
            (0x3378, 0x33e2),
            (0x33e4, 0x33ea),
            (0x6340, 0x634b),
            (0x6350, 0x63ac),
        ]
        .map(|(start, end)| executable_interval {
            start: pagezero_limit + start,
            end: pagezero_limit + end,
        }),
    )
    .map_err(|_| user_entry_error::invalid_bounds)?;
    user_entry_plan::with_executable_intervals(plan, intervals, entry_rip, 6, darwin_stack_top)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct startup_info {
    pub initializers: [u64; 2],
    pub ny_target: u64,
    pub rebase_target: u64,
}

pub(super) struct linked_image {
    pub client: &'static [u8; fixture_size],
    pub library: &'static [u8; library_size],
    pub reply: &'static [u8; reply_size],
    pub targets: [u64; 3],
    pub startup: startup_info,
}

pub(super) fn admit(
    client: &'static [u8],
    library: &'static [u8; library_size],
    reply: &'static [u8; reply_size],
) -> Result<linked_image, &'static str> {
    // Verify even the link edits that are never mapped into the caller.
    let client: &[u8; fixture_size] = client.try_into().map_err(|_| "darwin_startup_size")?;
    for (bytes, digest) in [
        (client.as_slice(), client_digest),
        (library.as_slice(), library_digest),
        (reply.as_slice(), reply_digest),
    ] {
        if <[u8; 32]>::from(Sha256::digest(bytes)) != digest {
            return Err("darwin_startup_digest");
        }
    }
    let plan = darwin_startup::resolve(client, [(library, library_base), (reply, reply_base)])
        .map_err(|_| "darwin_startup_link")?;
    let (targets, startup) = checked_targets(plan)?;
    Ok(linked_image {
        client,
        library,
        reply,
        targets,
        startup,
    })
}

fn checked_targets(plan: startup_plan) -> Result<([u64; 3], startup_info), &'static str> {
    // The pinned controller checks the resolved providers and entry points
    // independently. A pointer merely inside an RX page is insufficient.
    let expected = [
        (symbol::exit, library_base + 0x3a7),
        (symbol::error, reply_base + 0x340),
        (symbol::write, library_base + 0x378),
    ];
    let [ny] = plan.bindings;
    let [rebase] = plan.reply;
    if plan.entry != entry_rip
        || plan
            .client
            .iter()
            .enumerate()
            .any(|(i, b)| b.slot != got + 8 * i as u64 || (b.symbol, b.target) != expected[i])
        || ny.slot != library_got
        || ny.target != reply_base + 0x350
        || rebase.slot != rebase_slot
        || rebase.target != reply_base + 0x3b0
        || plan.initializers != [reply_base + 0x386, library_base + 0x3bf]
    {
        return Err("darwin_startup_layout");
    }
    Ok((
        plan.client.map(|b| b.target),
        startup_info {
            initializers: plan.initializers,
            ny_target: ny.target,
            rebase_target: rebase.target,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use anomalous_macho_adapter::{darwin_link::binding, darwin_startup::fixup};

    #[test]
    fn startup_returns_exclude_padding_constants_tables_and_link_edits() {
        let plan = super::super::darwin_mapping::plan().unwrap();
        let user = admission(&plan).unwrap();
        for offset in [
            0x3f8, 0x4cc, 0x4dd, 0x3378, 0x33e1, 0x33e4, 0x33e9, 0x6340, 0x634a, 0x6350, 0x6386,
            0x63ab,
        ] {
            assert!(user.accepts_return(pagezero_limit + offset, darwin_stack_top));
        }
        for offset in [
            0, 0x3f7, 0x4de, 0x1000, 0x2000, 0x3377, 0x33e2, 0x33e3, 0x33ea, 0x33ec, 0x4000,
            0x5000, 0x633f, 0x634b, 0x634f, 0x63ac, 0x63b0, 0x7000, 0x8000,
        ] {
            assert!(!user.accepts_return(pagezero_limit + offset, darwin_stack_top));
        }
    }

    #[test]
    fn startup_requires_each_provider_slot_and_initializer_in_order() {
        let targets = [0x1_0000_33a7, 0x1_0000_6340, 0x1_0000_3378];
        let plan = startup_plan {
            entry: entry_rip,
            initializers: [0x1_0000_6386, 0x1_0000_33bf],
            client: core::array::from_fn(|i| binding {
                slot: got + 8 * i as u64,
                symbol: [symbol::exit, symbol::error, symbol::write][i],
                target: targets[i],
            }),
            bindings: [fixup {
                slot: library_got,
                target: 0x1_0000_6350,
            }],
            reply: [fixup {
                slot: rebase_slot,
                target: 0x1_0000_63b0,
            }],
        };
        assert_eq!(checked_targets(plan).unwrap().0, targets);
        for change in 0..10 {
            let mut bad = plan;
            match change {
                0 => bad.entry += 1,
                1 => bad.client[0].slot += 8,
                2 => bad.client[1].target = library_base + 0x340,
                3 => bad.client[2].symbol = symbol::error,
                4 => bad.bindings[0].slot = rebase_slot,
                5 => bad.bindings[0].target = reply_base + 0x340,
                6 => bad.reply[0].slot += 8,
                7 => bad.reply[0].target = 0x3b0,
                8 => bad.initializers.reverse(),
                _ => bad.initializers[0] = bad.initializers[1],
            }
            assert!(checked_targets(bad).is_err());
        }
    }
}
