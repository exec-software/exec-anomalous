//! Inspect and initialize retained private content after owner/tree verification.
//!
//! Inspection is read-only: it permits mutable destination bytes only from the
//! graft's retained write admission, including after terminal withdrawal. The
//! separate population helper copies an independently selected sealed-source
//! interval into detached private destination pages and verifies each readback.
//! Neither helper admits use or changes permissions, ownership or cleanup state.

use super::{fnv, fnv_offset, page_bytes, valid_extent, wipe};
use crate::arch::x86_64::owned_mapping::pdpt_graft::retained_content_view;
use crate::arch::x86_64::owned_mapping::staged_mapping;
use crate::arch::x86_64::owned_source::{sealed_source_reader, source_memory};
use crate::memory::physical::physical_range;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::arch::x86_64) struct retained_byte_observation {
    /// Complete sealed source, not merely the immutable destination intervals.
    pub source_bytes: u64,
    /// Both hashes cover the complete initialized prefix, excluding zero slack.
    /// They are corruption observations and do not authenticate source identity.
    pub source_fnv64: u64,
    pub destination_fnv64: u64,
    pub immutable_bytes: u64,
    pub mutable_bytes: u64,
    pub zero_bytes: u64,
    pub initialized_bytes: u64,
    pub initialized_source_fnv64: u64,
    pub initialized_destination_fnv64: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::arch::x86_64) enum retained_byte_error {
    source_binding,
    geometry,
    source_independence,
    mutable_extent,
    source_read,
    destination_read,
    destination_write,
    initialization_readback,
    source_changed,
    immutable_destination_changed,
    slack_nonzero,
}

/// Revalidate the entire sealed source and every immutable destination byte.
/// Only complete-source mappings are supported here. A partial source prefix
/// must not silently substitute its digest for the binding's complete digest.
/// The view binds actual mapping owners and allocator lineage; the source lease
/// is revalidated with that same allocator and must be disjoint from every data
/// and table allocation in both mappings. Mutable bounds derive only from that
/// view's admitted write history, never from supplied extents or permission bits.
///
/// Both scratch arrays are volatile-wiped on every ordinary return. Any error
/// leaves a zero observation. This helper never repairs data or withdraws an
/// owner; the activation owner must bar ordinary use on failure. Successful
/// terminal inspection cannot reopen use or authorize physical reclamation.
///
/// # Safety
/// Preserve the verified view's authentic retained owners, independently trusted
/// source identity and exclusive physical alias throughout this call. Both roots
/// remain inactive under sole-BSP IF-clear/NMI-masked exclusion; no source, table,
/// destination or allocator mutation, dispatch or alias withdrawal may intervene.
/// Scratch arrays must be disjoint from each other and every physical extent.
/// The source_memory implementation's full access contract must hold. A matching
/// grant/digest is correlation metadata, not source or scheduler authority.
#[inline(never)]
pub(in crate::arch::x86_64) unsafe fn inspect_retained_bytes(
    view: retained_content_view<'_, '_>,
    reader: &sealed_source_reader<'_>,
    memory: &mut impl source_memory,
    scratch: (&mut [u8; 4096], &mut [u8; 4096]),
    observation: &mut retained_byte_observation,
) -> Result<(), retained_byte_error> {
    *observation = retained_byte_observation::default();
    let (source_scratch, destination_scratch) = scratch;
    // SAFETY: The caller preserves the verified view, source and access contract.
    let result =
        unsafe { inspect_inner(&view, reader, memory, source_scratch, destination_scratch) };
    wipe(source_scratch);
    wipe(destination_scratch);
    *observation = result?;
    Ok(())
}

unsafe fn inspect_inner(
    view: &retained_content_view<'_, '_>,
    reader: &sealed_source_reader<'_>,
    memory: &mut impl source_memory,
    source_scratch: &mut [u8; 4096],
    destination_scratch: &mut [u8; 4096],
) -> Result<retained_byte_observation, retained_byte_error> {
    let retained = view.retained_context();
    let creation = retained.creation();
    let binding = retained.binding();
    if reader.grant() != binding.grant()
        || reader.length() != binding.length()
        || reader.length() != creation.populated_byte_length()
    {
        return Err(retained_byte_error::source_binding);
    }
    let source = reader
        .verified_retained_range(view.allocator())
        .map_err(|_| retained_byte_error::source_binding)?;
    let mapping = view.mapping();
    let mut regions = mapping.plan().regions();
    let region = regions.next().ok_or(retained_byte_error::geometry)?;
    let data = mapping.data_range(0).ok_or(retained_byte_error::geometry)?;
    let length = reader.length();
    let permissions = region.permissions();
    if regions.next().is_some()
        || !valid_extent(source)
        || !valid_extent(data)
        || length == 0
        || source.length < length
        || source.length - length >= page_bytes
        || creation.data_pages().checked_mul(page_bytes) != Some(data.length)
        || data.length < length
        || data.length - length >= page_bytes
        || region.extent().start() != creation.base()
        || region.extent().end().checked_sub(creation.base()) != Some(data.length)
        || !permissions.user
        || permissions.writable
        || permissions.executable
    {
        return Err(retained_byte_error::geometry);
    }
    source_independent(source, view.caller_mapping())?;
    source_independent(source, mapping)?;
    let (mutable_start, mutable_end) = match view.mutable_destination_interval() {
        None => (0, 0),
        Some((offset, count)) => {
            let end = offset
                .checked_add(count)
                .ok_or(retained_byte_error::mutable_extent)?;
            if count == 0
                || !offset.is_multiple_of(page_bytes)
                || !count.is_multiple_of(page_bytes)
                || end > length
            {
                return Err(retained_byte_error::mutable_extent);
            }
            (offset, end)
        }
    };
    let mutable_bytes = mutable_end - mutable_start;
    let mut result = retained_byte_observation {
        source_bytes: length,
        source_fnv64: fnv_offset,
        destination_fnv64: fnv_offset,
        immutable_bytes: length - mutable_bytes,
        mutable_bytes,
        zero_bytes: data.length - length,
        ..retained_byte_observation::default()
    };
    let replacement = view.initialized_replacement();
    if let Some(request) = replacement {
        result.initialized_bytes = request.byte_length();
        result.initialized_source_fnv64 = fnv_offset;
        result.initialized_destination_fnv64 = fnv_offset;
    }
    let mut offset = 0;
    while offset < length {
        let count = (length - offset).min(page_bytes) as usize;
        let destination = physical_range::new(data.base + offset, count as u64);
        // SAFETY: Both complete physical extents and the reader's sealed logical
        // bounds were checked; retained owners/exclusion cover all accesses.
        unsafe {
            reader
                .read(offset, &mut source_scratch[..count], memory)
                .map_err(|_| retained_byte_error::source_read)?;
            if !memory.read(destination, &mut destination_scratch[..count]) {
                return Err(retained_byte_error::destination_read);
            }
        }
        result.source_fnv64 = fnv(result.source_fnv64, &source_scratch[..count]);
        // Preserve the whole pristine-source hash before reading the independent
        // source coordinate expected at this private destination page.
        if let Some(request) = replacement
            && (request.destination_offset()..request.destination_offset() + request.byte_length())
                .contains(&offset)
        {
            let source_offset = request.source_offset() + offset - request.destination_offset();
            // SAFETY: The validated request confines both independent extents to
            // complete initialized pages in the retained mapping and source.
            if source_offset != offset {
                unsafe { reader.read(source_offset, &mut source_scratch[..count], memory) }
                    .map_err(|_| retained_byte_error::source_read)?;
            }
            result.initialized_source_fnv64 =
                fnv(result.initialized_source_fnv64, &source_scratch[..count]);
            result.initialized_destination_fnv64 = fnv(
                result.initialized_destination_fnv64,
                &destination_scratch[..count],
            );
        }
        // Admitted extents contain whole initialized pages. Comparison still
        // uses logical offsets so no chunk boundary can widen the exemption.
        for index in 0..count {
            let position = offset + index as u64;
            if !(mutable_start..mutable_end).contains(&position)
                && source_scratch[index] != destination_scratch[index]
            {
                return Err(retained_byte_error::immutable_destination_changed);
            }
        }
        result.destination_fnv64 = fnv(result.destination_fnv64, &destination_scratch[..count]);
        offset += count as u64;
    }
    if result.source_fnv64 != binding.fnv64() {
        return Err(retained_byte_error::source_changed);
    }
    if result.zero_bytes != 0 {
        let count = result.zero_bytes as usize;
        let slack = physical_range::new(data.base + length, result.zero_bytes);
        // SAFETY: Slack belongs to the checked final data page; observe it
        // without clearing, copying or otherwise concealing corruption.
        if !unsafe { memory.read(slack, &mut destination_scratch[..count]) } {
            return Err(retained_byte_error::destination_read);
        }
        if destination_scratch[..count].iter().any(|byte| *byte != 0) {
            return Err(retained_byte_error::slack_nonzero);
        }
    }
    Ok(result)
}

/// Populate an owner-verified detached replacement from an independent sealed
/// source. Complete original source/destination verification precedes the first
/// write. A physical failure may leave a partial copy; the caller must quarantine
/// the transaction and retain every owner until explicit terminal cleanup.
///
/// # Safety
/// Preserve the detached view's allocator, roots, source and exclusive aliases;
/// no dispatch or mutation may intervene. Scratch must be separate from all RAM.
#[inline(never)]
pub(in crate::arch::x86_64) unsafe fn populate_retained_write(
    view: retained_content_view<'_, '_>,
    reader: &sealed_source_reader<'_>,
    memory: &mut impl source_memory,
    scratch: (&mut [u8; 4096], &mut [u8; 4096]),
) -> Result<(), retained_byte_error> {
    let result = (|| {
        let request = view
            .pending_replacement()
            .ok_or(retained_byte_error::mutable_extent)?;
        // SAFETY: The detached view and genuine independent source are retained.
        unsafe { inspect_inner(&view, reader, memory, scratch.0, scratch.1) }?;
        let data = view
            .mapping()
            .data_range(0)
            .ok_or(retained_byte_error::geometry)?;
        let mut offset = 0;
        while offset < request.byte_length() {
            let destination = physical_range::new(
                data.base + request.destination_offset() + offset,
                page_bytes,
            );
            // SAFETY: Request and view bind complete independent source and
            // private destination extents. RX and neighbouring RO bytes are out
            // of range; no leaf has acquired W and the parent remains detached.
            unsafe {
                reader
                    .read(request.source_offset() + offset, scratch.0, memory)
                    .map_err(|_| retained_byte_error::source_read)?;
                if !memory.write(destination, scratch.0) {
                    return Err(retained_byte_error::destination_write);
                }
                if !memory.read(destination, scratch.1) {
                    return Err(retained_byte_error::destination_read);
                }
            }
            if scratch.0 != scratch.1 {
                return Err(retained_byte_error::initialization_readback);
            }
            offset += page_bytes;
        }
        Ok(())
    })();
    wipe(scratch.0);
    wipe(scratch.1);
    result
}

fn source_independent(
    source: physical_range,
    mapping: &staged_mapping,
) -> Result<(), retained_byte_error> {
    let source_end = source.end().ok_or(retained_byte_error::geometry)?;
    let disjoint = |owned: physical_range| {
        valid_extent(owned)
            && owned
                .end()
                .is_some_and(|end| source.base >= end || owned.base >= source_end)
    };
    if !mapping.table_range().is_some_and(disjoint) {
        return Err(retained_byte_error::source_independence);
    }
    for (index, _) in mapping.plan().regions().enumerate() {
        if !mapping.data_range(index).is_some_and(disjoint) {
            return Err(retained_byte_error::source_independence);
        }
    }
    Ok(())
}

// Exercise every ownership extent without manufacturing overlapping allocator
// leases or adding a production constructor for the verified borrowed view.
#[cfg(test)]
pub(in crate::arch::x86_64) fn test_source_independent(
    source: physical_range,
    mapping: &staged_mapping,
) -> Result<(), retained_byte_error> {
    source_independent(source, mapping)
}
