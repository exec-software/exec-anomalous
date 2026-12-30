//! One guest-side link of two immutable Mach-O files (ADR 0276).
//! No filesystem search, import service or writable user fixup phase.
#![forbid(unsafe_code)]

use super::darwin_application_fixture::{entry_rip, pagezero_limit};
use super::darwin_mapping::darwin_stack_top;
use super::mapping_plan::mapping_plan;
use super::user_entry_plan::{user_entry_error, user_entry_plan};
use crate::task::{executable_interval, executable_interval_set};
use anomalous_macho_adapter::darwin_link::{self, link_plan, symbol};
use sha2::{Digest, Sha256};

pub(super) const fixture_size: usize = 8568;
pub(super) const library_size: usize = 4424;
pub(super) const library_base: u64 = pagezero_limit + 0x3000;
pub(super) const got: u64 = pagezero_limit + 0x1000;
const client_digest: [u8; 32] = [
    0xc6, 0x46, 0x45, 0x5e, 0x3e, 0x36, 0xe8, 0x4d, 0xf8, 0x1a, 0x4e, 0x7a, 0x3d, 0x81, 0x94, 0x60,
    0x18, 0x75, 0x7e, 0x19, 0x8a, 0x6f, 0x27, 0x45, 0x4f, 0xc0, 0xc6, 0xf4, 0x7a, 0x8e, 0x9f, 0xa3,
];
const library_digest: [u8; 32] = [
    0x81, 0x8e, 0xa0, 0xea, 0x83, 0xe0, 0xec, 0xf7, 0x0d, 0x2e, 0xab, 0x4a, 0xbe, 0x28, 0xa6, 0x62,
    0x6a, 0x61, 0x14, 0x6f, 0xd9, 0x0b, 0x88, 0xb1, 0x92, 0xcb, 0x83, 0xef, 0xc0, 0x7d, 0x22, 0xcf,
];

/// Only instructions and the three indirect jumps are return sites. Exclude
/// the alignment byte, string, headers, pointer table and both link edits.
pub(super) fn admission(plan: &mapping_plan) -> Result<user_entry_plan, user_entry_error> {
    let intervals = executable_interval_set::new(&[
        executable_interval {
            start: entry_rip,
            end: pagezero_limit + 0x46f,
        },
        executable_interval {
            start: pagezero_limit + 0x470,
            end: pagezero_limit + 0x482,
        },
        executable_interval {
            start: library_base + 0x210,
            end: library_base + 0x2a6,
        },
    ])
    .map_err(|_| user_entry_error::invalid_bounds)?;
    user_entry_plan::with_executable_intervals(plan, intervals, entry_rip, 3, darwin_stack_top)
}

pub(super) struct linked_image {
    pub library: &'static [u8; library_size],
    pub targets: [u64; 3],
}

pub(super) fn admit(
    client: &[u8],
    library: &'static [u8; library_size],
) -> Result<linked_image, &'static str> {
    // Authenticate both complete files, including metadata the task never maps.
    if client.len() != fixture_size || <[u8; 32]>::from(Sha256::digest(client)) != client_digest {
        return Err("darwin_dynamic_client");
    }
    if <[u8; 32]>::from(Sha256::digest(library)) != library_digest {
        return Err("darwin_dynamic_library");
    }
    let plan =
        darwin_link::resolve(client, library, library_base).map_err(|_| "darwin_dynamic_link")?;
    Ok(linked_image {
        library,
        targets: checked_targets(plan)?,
    })
}

fn checked_targets(plan: link_plan) -> Result<[u64; 3], &'static str> {
    let names = [symbol::exit, symbol::error, symbol::write];
    if plan.entry != entry_rip
        || plan.bindings.iter().enumerate().any(|(i, b)| {
            b.slot != got + i as u64 * 8
                || b.symbol != names[i]
                || !(library_base + 0x210..library_base + 0x2a6).contains(&b.target)
                || plan.bindings[..i]
                    .iter()
                    .any(|other| other.target == b.target)
        })
    {
        return Err("darwin_dynamic_layout");
    }
    Ok(plan.bindings.map(|b| b.target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use anomalous_macho_adapter::darwin_link::binding;

    #[test]
    fn executable_membership_excludes_metadata_and_gaps() {
        let plan = super::super::darwin_mapping::plan().unwrap();
        let user = admission(&plan).unwrap();
        for offset in [0x3c0, 0x46e, 0x470, 0x481, 0x3210, 0x3225, 0x3255, 0x32a5] {
            assert!(user.accepts_return(pagezero_limit + offset, darwin_stack_top));
        }
        for offset in [
            0, 0x3bf, 0x46f, 0x482, 0x1000, 0x2000, 0x3000, 0x320f, 0x32a6, 0x4000,
        ] {
            assert!(!user.accepts_return(pagezero_limit + offset, darwin_stack_top));
        }
    }

    #[test]
    fn only_checked_unique_slots_and_function_addresses_reach_the_got() {
        let targets = [
            library_base + 0x23f,
            library_base + 0x257,
            library_base + 0x210,
        ];
        let plan = link_plan {
            entry: entry_rip,
            bindings: core::array::from_fn(|i| binding {
                slot: got + 8 * i as u64,
                target: targets[i],
                symbol: [symbol::exit, symbol::error, symbol::write][i],
            }),
        };
        assert_eq!(checked_targets(plan), Ok(targets));
        assert!(
            checked_targets(link_plan {
                entry: entry_rip + 1,
                ..plan
            })
            .is_err()
        );
        for i in 0..3 {
            for change in 0..5 {
                let mut bad = plan;
                match change {
                    0 => bad.bindings[i].slot += 8,
                    1 => bad.bindings[i].symbol = plan.bindings[(i + 1) % 3].symbol,
                    2 => bad.bindings[i].target = library_base + 0x20f,
                    3 => bad.bindings[i].target = library_base + 0x2a6,
                    _ => bad.bindings[i].target = targets[(i + 1) % 3],
                }
                assert!(checked_targets(bad).is_err());
            }
        }
    }
}
