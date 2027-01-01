//! An external Darwin PIE and a closed catalog of Ny runtime providers (ADR 0314).
//! Firmware can supply a program, never addresses, fixup targets or new grants.
#![cfg_attr(
    any(test, feature = "semantic_surface_presentation_test"),
    allow(dead_code)
)]

use super::darwin_application_fixture::{self as fixture, pagezero_limit};
use super::darwin_mapping::{self, darwin_stack_top};
use super::darwin_startup_fixture as runtime;
use super::fw_cfg::{self, firmware_ports};
use super::mapping_plan::mapping_plan;
use super::paging::page_size;
use super::scheduler_test::scheduler_frame;
use super::user_entry_plan::{user_entry_error, user_entry_plan};
use crate::task::{executable_interval, executable_interval_set};
use anomalous_macho_adapter::{
    darwin_discovery::{self, discovery_plan, placement, span},
    darwin_link::symbol,
    darwin_trap::{self, unix_number},
};
use core::ptr;
use sha2::{Digest, Sha256};

pub(super) mod process;

const capacity: usize = 3 * page_size as usize;
static mut source: [u8; capacity] = [0; capacity];

fn file_length(info: &[u8; 40]) -> Result<usize, &'static str> {
    let length = u64::from_le_bytes(info[..8].try_into().unwrap());
    if !(2 * page_size + 1..=3 * page_size).contains(&length) {
        return Err("darwin_client_size");
    }
    Ok(length as usize)
}

fn read_file(
    ports: &mut impl firmware_ports,
    name: &'static [u8],
    data: &mut [u8],
) -> Result<(), &'static str> {
    fw_cfg::select_file(ports, data.len() as u64, name).map_err(|_| "darwin_client_file")?;
    ports.read_bytes(data);
    Ok(())
}

/// # Safety
/// Sole BSP, IF and NMI masked, before publishing any task. The controller
/// holds a one-shot boot latch. Never write the buffer after returning it.
pub(super) unsafe fn provision() -> Result<&'static [u8], &'static str> {
    if super::interrupts::interrupts_enabled() {
        return Err("darwin_client_interrupts");
    }
    let mut ports = fw_cfg::hardware_ports;
    let mut info = [0; 40];
    read_file(&mut ports, b"opt/anomalous-darwin-info", &mut info)?;
    let len = file_length(&info)?;
    // SAFETY: The one boot invocation owns the entire BSS array exclusively.
    let client = unsafe { &mut (&mut *ptr::addr_of_mut!(source))[..len] };
    read_file(&mut ports, b"opt/anomalous-darwin-client", client)?;
    // The descriptor identifies the host's chosen file. It is evidence of
    // consistent transfer. Structural admission remains mandatory.
    if <[u8; 32]>::from(Sha256::digest(&*client)) != info[8..] {
        return Err("darwin_client_digest");
    }
    Ok(client)
}

pub(super) fn is_provisioned(bytes: &[u8]) -> bool {
    ptr::eq(bytes.as_ptr(), ptr::addr_of!(source).cast::<u8>())
        && (8193..=capacity).contains(&bytes.len())
}

/// Keep this exact selection with its owner for a second independent
/// mapping and return-interval check before the first allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct geometry {
    pub bases: [u64; 3],
    pub entry: u64,
    intervals: [executable_interval; 6],
}
fn interval(s: span) -> executable_interval {
    executable_interval {
        start: s.start,
        end: s.end,
    }
}

impl geometry {
    fn new(images: [placement; 3], entry: u64, ny: u64) -> Result<Self, &'static str> {
        let [app, calls, reply] = images;
        let bases = images.map(|i| i.base);
        if bases.iter().any(|&b| {
            !b.is_multiple_of(page_size)
                || !(pagezero_limit + page_size..=pagezero_limit + 509 * page_size).contains(&b)
        }) || bases.windows(2).any(|s| s[0] + 3 * page_size > s[1])
            || !(app.code.start..app.code.end).contains(&entry)
            || images.iter().any(|p| {
                [Some(p.code), p.stubs, p.constant]
                    .into_iter()
                    .flatten()
                    .any(|s| s.start < p.base || s.start >= s.end || s.end > p.base + page_size)
            })
        {
            return Err("darwin_placement");
        }
        let app_jump = app.stubs.ok_or("darwin_client_stubs")?;
        let calls_jump = calls.stubs.ok_or("darwin_provider_stubs")?;
        // The authenticated reply image has an eleven-byte errno accessor
        // followed by alignment padding, then the exported Ny routine.
        let accessor_end = reply.code.start + 11;
        if accessor_end > ny
            || ny >= reply.code.end
            || app.code.end > app_jump.start
            || calls.code.end > calls_jump.start
            || app.constant.is_none_or(|s| s.start < app_jump.end)
            || reply.constant.is_none_or(|s| s.start < reply.code.end)
        {
            return Err("darwin_code_extent");
        }
        Ok(Self {
            bases,
            entry,
            intervals: [
                interval(app.code),
                interval(app_jump),
                interval(calls.code),
                interval(calls_jump),
                executable_interval {
                    start: reply.code.start,
                    end: accessor_end,
                },
                executable_interval {
                    start: ny,
                    end: reply.code.end,
                },
            ],
        })
    }
    pub(super) fn mapping(&self) -> Result<mapping_plan, super::mapping_plan::plan_error> {
        darwin_mapping::image_plan(self.bases)
    }
    pub(super) fn admission(
        &self,
        plan: &mapping_plan,
    ) -> Result<user_entry_plan, user_entry_error> {
        let intervals = executable_interval_set::new(&self.intervals)
            .map_err(|_| user_entry_error::invalid_bounds)?;
        user_entry_plan::with_executable_intervals(plan, intervals, self.entry, 6, darwin_stack_top)
    }
}

#[derive(Clone, Copy)]
pub(super) struct selection {
    pub plan: discovery_plan,
    pub geometry: geometry,
    pub seed: u64,
    pub digest: [u8; 32],
    pub client: &'static [u8],
    pub message: &'static [u8],
    /// Return PC of the shim's call to _exit after main returns.
    pub main_return: Option<u64>,
    pub buffer: u64,
    pub write_return: u64,
    pub exit_return: u64,
}

pub(super) struct linked_image {
    pub client: &'static [u8],
    pub library: &'static [u8; runtime::library_size],
    pub reply: &'static [u8; runtime::reply_size],
    pub targets: [u64; 3],
    pub startup: runtime::startup_info,
    pub selected: selection,
}

fn trap_return(library: &[u8], base: u64, start: u64, end: u64) -> Result<u64, &'static str> {
    let code = library
        .get((start - base) as usize..(end - base) as usize)
        .ok_or("darwin_wrapper_extent")?;
    let mut sites = code
        .windows(2)
        .enumerate()
        .filter(|(_, b)| *b == [0x0f, 0x05]);
    let (offset, _) = sites.next().ok_or("darwin_wrapper_opcode")?;
    if sites.next().is_some() {
        return Err("darwin_wrapper_ambiguous");
    }
    Ok(start + offset as u64 + 2)
}

pub(super) fn admit(
    client: &'static [u8],
    library: &'static [u8; runtime::library_size],
    reply: &'static [u8; runtime::reply_size],
    free: usize,
) -> Result<linked_image, &'static str> {
    if <[u8; 32]>::from(Sha256::digest(library)) != runtime::library_digest
        || <[u8; 32]>::from(Sha256::digest(reply)) != runtime::reply_digest
    {
        return Err("darwin_catalog_digest");
    }
    // Round free 4 KiB frames to the next 8 MiB bucket. Layout variation
    // is deterministic so the host can reproduce each run from boot evidence.
    let seed = free.div_ceil(2048) as u64 * 8;
    let reverse = seed.is_multiple_of(64);
    let catalog: [&[u8]; 2] = if reverse {
        [reply, library]
    } else {
        [library, reply]
    };
    let plan =
        darwin_discovery::resolve(client, catalog, seed).map_err(|_| "darwin_discovery_link")?;
    let [app, calls, leaf] = plan.images;
    let geometry = geometry::new(plan.images, plan.entry, plan.ny.target)?;
    if plan.library_indices != if reverse { [1, 0] } else { [0, 1] }
        || plan.ny.slot != calls.base + page_size
        || plan.rebase.slot != leaf.base + page_size
        || leaf
            .constant
            .is_none_or(|s| s.start != plan.rebase.target || s.end - s.start != 8)
        || !(leaf.code.start..leaf.code.end).contains(&plan.initializers[0])
        || !(calls.code.start..calls.code.end).contains(&plan.initializers[1])
        || plan.client().len() != plan.direct_count + 1
    {
        return Err("darwin_catalog_layout");
    }
    let mut targets = [0; 3];
    let mut write = None;
    let mut exit = None;
    for (i, b) in plan.client().iter().enumerate() {
        let provider = if b.symbol == symbol::error {
            leaf
        } else {
            calls
        };
        if b.slot != app.base + page_size + 8 * i as u64
            || !(provider.code.start..provider.code.end).contains(&b.target)
        {
            return Err("darwin_discovery_slot");
        }
        targets[i] = b.target;
        match b.symbol {
            symbol::write => write = Some(b.target),
            symbol::exit => exit = Some(b.target),
            symbol::error => {}
        }
    }
    let exit = exit.ok_or("darwin_exit_export")?;
    let write_return = trap_return(
        library,
        calls.base,
        write.ok_or("darwin_write_export")?,
        exit,
    )?;
    let exit_return = trap_return(library, calls.base, exit, plan.initializers[1])?;
    let constant = app.constant.ok_or("darwin_client_constant")?;
    let bytes = &client[(constant.start - app.base) as usize..(constant.end - app.base) as usize];
    let main_return = plan.main_return(client);
    let message = client_message(bytes, main_return.is_some()).ok_or("darwin_client_message")?;
    let selected = selection {
        plan,
        geometry,
        seed,
        digest: Sha256::digest(client).into(),
        client,
        message,
        main_return,
        buffer: constant.start,
        write_return,
        exit_return,
    };
    Ok(linked_image {
        client,
        library,
        reply,
        targets,
        selected,
        startup: runtime::startup_info {
            initializers: plan.initializers,
            ny_target: plan.ny.target,
            rebase_target: plan.rebase.target,
        },
    })
}

/// One extra trap slot is reserved for exit. A returning C client may
/// write a payload in parts and start it again only at a payload boundary.
pub(super) const max_writes: usize = 8;

fn next_slice(
    message: &[u8],
    base: u64,
    committed: usize,
    address: u64,
    count: u64,
) -> Option<&[u8]> {
    let offset = committed.checked_rem(message.len())?;
    let count = usize::try_from(count).ok()?;
    if count == 0
        || committed.checked_add(count)? > fixture::output_capacity
        || address != base.checked_add(offset as u64)?
    {
        return None;
    }
    message.get(offset..offset.checked_add(count)?)
}

pub(super) fn main_complete(writes: usize, committed: usize, length: usize) -> bool {
    (1..=max_writes).contains(&writes)
        && (writes..=fixture::output_capacity).contains(&committed)
        && length != 0
        && committed.is_multiple_of(length)
        && committed / length <= writes
}

impl selection {
    pub(super) fn write_bytes(
        &self,
        f: scheduler_frame,
        site: fixture::write_site,
        committed: usize,
    ) -> Option<&'static [u8]> {
        let fd = match site {
            fixture::write_site::invalid_descriptor => u64::from(u32::MAX),
            fixture::write_site::standard_output => 1,
        };
        if f.instruction_pointer != self.write_return || f.destination_index != fd {
            return None;
        }
        fixture::held_trap(
            f.accumulator,
            [
                fd,
                f.source_index,
                f.data,
                f.register_10,
                f.register_8,
                f.register_9,
            ],
        )?;
        if self.main_return.is_some() {
            if site != fixture::write_site::standard_output {
                return None;
            }
            next_slice(self.message, self.buffer, committed, f.source_index, f.data)
        } else {
            (committed == 0 && f.source_index == self.buffer && f.data == self.message.len() as u64)
                .then_some(self.message)
        }
    }

    pub(super) fn matches_exit(&self, f: scheduler_frame) -> bool {
        f.instruction_pointer == self.exit_return
            && f.accumulator == darwin_trap::unix_selector(unix_number::exit)
            && [
                f.destination_index,
                f.source_index,
                f.data,
                f.register_10,
                f.register_8,
                f.register_9,
            ] == [0; 6]
    }

    /// Verify the live return address names an E8 call via the exact
    /// six-byte stub and GOT slot for this operation. Local frame size and
    /// the register allocation of the C compiler are immaterial.
    pub(super) fn observes_call(&self, exiting: bool, return_pc: u64) -> bool {
        let app = self.plan.images[0];
        let Some(stubs) = app.stubs else { return false };
        if return_pc < app.code.start + 5
            || return_pc > app.code.end
            || (!exiting && return_pc == app.code.end)
        {
            return false;
        }
        let Some(stub) = relative_target(self.client, app.base, return_pc, &[0xe8]) else {
            return false;
        };
        if !(stubs.start..stubs.end).contains(&stub) || !(stub - stubs.start).is_multiple_of(6) {
            return false;
        }
        let slot = relative_target(self.client, app.base, stub + 6, &[0xff, 0x25]);
        let expected = if exiting { symbol::exit } else { symbol::write };
        self.plan
            .client()
            .iter()
            .any(|b| b.symbol == expected && Some(b.slot) == slot)
    }
}

fn relative_target(image: &[u8], base: u64, next: u64, opcode: &[u8]) -> Option<u64> {
    let end = next.checked_sub(base)? as usize;
    let bytes = image
        .get(end.checked_sub(4 + opcode.len())?..end)?
        .strip_prefix(opcode)?;
    next.checked_add_signed(i32::from_le_bytes(bytes.try_into().ok()?) as i64)
}

fn client_message(bytes: &[u8], returning: bool) -> Option<&[u8]> {
    let message = bytes.strip_suffix(&[0])?;
    let allowed = if returning {
        (1..=fixture::output_capacity).contains(&message.len())
    } else {
        message.len() == fixture::message.len()
    };
    allowed.then_some(message)
}

/// The shim calls main and later calls _exit with the same stack depth.
/// While main is running, its return PC is still in the shim's call slot.
/// At exit the slot has been reused. No C frame-pointer convention is needed.
pub(super) fn main_stack_matches(
    exiting: bool,
    stack: u64,
    words: [u64; 2],
    shim_slot: u64,
    exit_pc: u64,
) -> bool {
    let slot_address = darwin_stack_top - 40;
    stack_matches(0, stack, words)
        && if exiting {
            stack == slot_address && shim_slot == exit_pc
        } else {
            stack < slot_address && shim_slot.checked_add(7) == Some(exit_pc)
        }
}

pub(super) fn stack_matches(call: usize, stack: u64, words: [u64; 2]) -> bool {
    let Some(errno) = [0, 9, 9].get(call).copied() else {
        return false;
    };
    stack % 16 == 8
        && (darwin_stack_top - darwin_mapping::darwin_stack_bytes..=darwin_stack_top - 40)
            .contains(&stack)
        && words == [0x1357_9bdf_0000_0000 | errno, 0x626f_756e_6400_0002]
}

#[cfg(test)]
mod tests {
    use super::*;

    // Section extents from the two C clients and their common providers.
    // Only the direct client's __text is contiguous with its stubs.
    fn placements(pages: [u64; 3], direct: bool) -> [placement; 3] {
        let [app, calls, reply] = pages.map(|p| pagezero_limit + p * page_size);
        let at = |base: u64, start: u64, end: u64| span {
            start: base + start,
            end: base + end,
        };
        let (entry, end, jumps, data) = if direct {
            (0x3f8, 0x4cc, 0x4cc, 0x4de)
        } else {
            (0x3c0, 0x44d, 0x450, 0x45c)
        };
        [
            placement {
                base: app,
                code: at(app, entry, end),
                stubs: Some(at(app, jumps, data)),
                constant: Some(at(app, data, data + 11)),
            },
            placement {
                base: calls,
                code: at(calls, 0x378, 0x3e2),
                stubs: Some(at(calls, 0x3e4, 0x3ea)),
                constant: None,
            },
            placement {
                base: reply,
                code: at(reply, 0x340, 0x3ac),
                stubs: None,
                constant: Some(at(reply, 0x3b0, 0x3b8)),
            },
        ]
    }

    #[test]
    fn both_slides_keep_padding_constants_slots_and_link_edits_out_of_returns() {
        // Page offsets for the 96 MiB and 320 MiB runs.
        for pages in [[97, 296, 350], [154, 316, 371]] {
            for direct in [false, true] {
                let images = placements(pages, direct);
                let entry = images[0].code.start;
                let ny = images[2].base + 0x350;
                let layout = geometry::new(images, entry, ny).unwrap();
                let plan = layout.mapping().unwrap();
                let user = layout.admission(&plan).unwrap();
                assert!(layout.admission(&darwin_mapping::plan().unwrap()).is_err());
                assert_eq!(plan.data_pages(), 8);
                assert_eq!(plan.tables().len(), 7);
                let mut regions = plan.regions();
                for image in images {
                    for (offset, executable) in [(0, true), (page_size, false)] {
                        let region = regions.next().unwrap();
                        assert_eq!(region.extent().start(), image.base + offset);
                        assert_eq!(region.extent().page_count(), 1);
                        let perms = region.permissions();
                        assert!(perms.user && !perms.writable);
                        assert_eq!(perms.executable, executable);
                    }
                    for pc in image.base..image.base + page_size {
                        let inside = |s: span| (s.start..s.end).contains(&pc);
                        let padding = (images[2].base + 0x34b..ny).contains(&pc);
                        let expected =
                            (inside(image.code) && !padding) || image.stubs.is_some_and(inside);
                        assert_eq!(
                            user.accepts_return(pc, darwin_stack_top),
                            expected,
                            "{pc:#x}"
                        );
                    }
                    for page in [1, 2] {
                        assert!(
                            !user.accepts_return(image.base + page * page_size, darwin_stack_top)
                        );
                    }
                }
                assert_eq!(regions.next().unwrap().extent().end(), darwin_stack_top);
                assert!(regions.next().is_none());
            }
        }
    }

    #[test]
    fn placement_requires_separate_lanes_and_well_ordered_sections() {
        for pages in [[0, 4, 7], [1, 3, 6], [1, 4, 510], [4, 1, 7]] {
            let images = placements(pages, false);
            assert_eq!(
                geometry::new(images, images[0].code.start, images[2].base + 0x350),
                Err("darwin_placement")
            );
        }
        let images = placements([1, 4, 7], false);
        let entry = images[0].code.start;
        let ny = images[2].base + 0x350;
        assert!(geometry::new(images, entry, ny).is_ok());
        assert!(geometry::new(images, images[0].code.end, ny).is_err());
        assert!(geometry::new(images, entry, images[2].code.start + 10).is_err());
        assert!(geometry::new(images, entry, images[2].code.end).is_err());
        let mut bad = images;
        bad[1].code.end = bad[1].stubs.unwrap().start + 1;
        assert_eq!(geometry::new(bad, entry, ny), Err("darwin_code_extent"));
        let mut bad = images;
        bad[0].constant.as_mut().unwrap().end = images[0].base + page_size + 1;
        assert_eq!(geometry::new(bad, entry, ny), Err("darwin_placement"));
    }

    #[test]
    fn descriptor_requires_a_nonempty_bounded_link_edit_page() {
        let length = |n: u64| {
            let mut info = [0xff; 40];
            info[..8].copy_from_slice(&n.to_le_bytes());
            file_length(&info)
        };
        for n in [0, 2 * page_size, 3 * page_size + 1, u64::MAX] {
            assert_eq!(length(n), Err("darwin_client_size"));
        }
        assert_eq!(length(2 * page_size + 1), Ok(8193));
        assert_eq!(length(3 * page_size), Ok(capacity));
    }

    #[test]
    fn returning_main_has_bounded_output_and_two_distinct_live_return_pcs() {
        let bytes = [0; fixture::output_capacity + 2];
        for n in 0..=fixture::output_capacity + 1 {
            assert_eq!(
                client_message(&bytes[..=n], true).is_some(),
                (1..=256).contains(&n)
            );
            assert_eq!(client_message(&bytes[..=n], false).is_some(), n == 10);
        }
        assert_eq!(client_message(b"a\0b\0", true), Some(&b"a\0b"[..]));
        assert_eq!(client_message(b"a", true), None);
        let slot = darwin_stack_top - 40;
        let clean = [0x1357_9bdf_0000_0000, 0x626f_756e_6400_0002];
        for (exiting, stack, saved) in [(false, slot - 16, 0x1234), (true, slot, 0x123b)] {
            let check = |rsp, words, pc| main_stack_matches(exiting, rsp, words, pc, 0x123b);
            assert!(check(stack, clean, saved));
            assert!(!check(stack, clean, saved + 1));
            assert!(!check(stack, [clean[0] | 9, clean[1]], saved));
            assert!(!check(stack, [clean[0], clean[1] ^ 1], saved));
            assert!(!check(stack + 1, clean, saved));
        }
        assert!(!main_stack_matches(false, slot, clean, 0x1234, 0x123b));
        assert!(!main_stack_matches(true, slot - 16, clean, 0x123b, 0x123b));
        assert!(!main_stack_matches(false, slot - 16, clean, u64::MAX, 6));
    }

    #[test]
    fn writes_advance_only_within_the_payload_and_restart_at_its_boundary() {
        let text = b"a\0bc";
        let at = |committed, address, count| next_slice(text, 100, committed, address, count);
        assert_eq!(at(0, 100, 2), Some(&text[..2]));
        assert_eq!(at(2, 102, 2), Some(&text[2..]));
        assert_eq!(at(4, 100, 4), Some(&text[..]));
        for bad in [
            at(0, 101, 1),
            at(0, 100, 0),
            at(2, 100, 2),
            at(2, 103, 1),
            at(3, 103, 2),
            at(4, 104, 1),
            at(256, 100, 1),
            at(0, 100, u64::MAX),
            at(usize::MAX, 103, 1),
            next_slice(b"", 100, 0, 100, 1),
            next_slice(text, u64::MAX, 1, 0, 1),
        ] {
            assert_eq!(bad, None);
        }
        let full = [1; 256];
        assert_eq!(next_slice(&full, 3, 255, 258, 1), Some(&full[255..]));
        assert_eq!(next_slice(&full[..129], 3, 129, 3, 128), None);
    }

    #[test]
    fn returning_main_finishes_only_on_bounded_complete_payloads() {
        for n in 1..=8 {
            assert!(main_complete(n, 256, 256));
            assert!(main_complete(n, n * 32, 32));
        }
        for (calls, bytes, length) in [
            (0, 0, 1),
            (0, 1, 1),
            (1, 0, 1),
            (1, 1, 0),
            (2, 1, 1),
            (1, 8, 4),
            (2, 255, 128),
            (2, 257, 1),
            (8, 15, 8),
            (9, 9, 1),
        ] {
            assert!(!main_complete(calls, bytes, length));
        }
    }

    #[test]
    fn frame_depth_can_vary_but_markers_and_errno_must_match_the_call() {
        let initial = [0x1357_9bdf_0000_0000, 0x626f_756e_6400_0002];
        let failed = [initial[0] | 9, initial[1]];
        let bottom = darwin_stack_top - darwin_mapping::darwin_stack_bytes;
        for rsp in [darwin_stack_top - 40, darwin_stack_top - 120, bottom + 8] {
            assert!(stack_matches(0, rsp, initial));
            assert!(!stack_matches(0, rsp, failed));
            for call in [1, 2] {
                assert!(stack_matches(call, rsp, failed));
                assert!(!stack_matches(call, rsp, initial));
                assert!(!stack_matches(call, rsp, [9, failed[1]]));
                assert!(!stack_matches(call, rsp, [failed[0], failed[1] ^ 1]));
            }
            assert!(!stack_matches(3, rsp, failed));
        }
        for rsp in [
            bottom - 8,
            bottom,
            darwin_stack_top - 32,
            darwin_stack_top - 24,
        ] {
            assert!(!stack_matches(0, rsp, initial));
        }
    }

    #[test]
    fn relative_calls_and_stubs_check_opcodes_extents_and_signed_displacements() {
        let image = [0xe8, 2, 0, 0, 0, 0xff, 0x25, 0xf5, 0xff, 0xff, 0xff];
        let base = pagezero_limit;
        let call = &[0xe8];
        let jump = &[0xff, 0x25];
        assert_eq!(
            relative_target(&image, base, base + 5, call),
            Some(base + 7)
        );
        assert_eq!(relative_target(&image, base, base + 11, jump), Some(base));
        assert_eq!(
            relative_target(&image, base, base + 11, &[0xff, 0x24]),
            None
        );
        for next in [base - 1, base + 4, base + 12] {
            assert_eq!(relative_target(&image, base, next, call), None);
        }
        assert_eq!(relative_target(&image, u64::MAX - 5, u64::MAX, call), None);
        assert_eq!(relative_target(&image[5..], 0, 6, jump), None);
    }

    #[test]
    fn unauthenticated_catalog_fails_before_client_parsing() {
        let result = admit(
            &[],
            &[0; runtime::library_size],
            &[0; runtime::reply_size],
            0,
        );
        assert_eq!(result.err(), Some("darwin_catalog_digest"));
    }
}
