//! Explicit host admission for an authenticated bundled core catalogue.

use crate::{
    admit_with_limit, admitted_program, context_interop, edition_syntax, encode_plan, error, kind,
    maximum_name_bytes, parse_profile, record_identifier, record_layout, validation_purpose,
    validation_workspace,
};

pub use crate::context_interop::maximum_decoded_bytes;
pub const derivation_profile: u32 = 46;
pub const maximum_edition_bytes: usize = 224 * 1024;
pub const maximum_image_bytes: usize = crate::image_header_bytes
    + crate::manifest_header_bytes
    + crate::maximum_intent_bytes
    + maximum_edition_bytes;

pub(super) fn parse<'a>(
    edition: &'a [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
) -> Result<(), error> {
    if edition.len() <= crate::maximum_edition_bytes {
        return context_interop::parse(edition, scratch, workspace, purpose);
    }
    if edition.len() > maximum_edition_bytes || !edition.starts_with(b"# NIL Textual Module\n") {
        return Err(error::edition);
    }
    workspace.parse_with_syntax(
        edition,
        parse_profile::choice_records,
        purpose,
        edition_syntax::text_bundled_contracts,
    )
}

/// Validate an edition and derive a package bound to its exact source bytes.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    parse(edition, scratch, workspace, validation_purpose::production)?;
    encode_plan(edition, output, &workspace.plan, derivation_profile)
}

/// Recheck the tagged edition and required services against the caller's ceiling.
pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    admit_with_limit(
        image,
        ceiling,
        workspace,
        derivation_profile,
        maximum_edition_bytes,
        |workspace, edition| parse(edition, scratch, workspace, validation_purpose::production),
    )
}

fn envelope_identity(name: &str) -> Option<(&str, &str)> {
    let (base, argument) = name.split_once('<')?;
    let argument = argument.strip_suffix('>')?;
    let namespace = base.strip_suffix("::Envelope")?;
    (argument.strip_suffix("::Meter") == Some(namespace)).then_some((base, argument))
}

pub(super) fn concrete_envelope(name: &str) -> Result<Option<&str>, error> {
    let Some((base, argument)) = envelope_identity(name) else {
        return Ok(None);
    };
    if name.len() > maximum_name_bytes {
        return Err(error::limit);
    }
    record_identifier(base)?;
    record_identifier(argument)?;
    Ok(Some(base))
}

pub(super) fn specialized_receiver_name(name: &str) -> Option<&str> {
    name.strip_prefix("Envelope__item_fingerprint__")
}

pub(super) fn matches_mangled_name(mut mangled: &str, nominal: &str) -> bool {
    let mut parts = nominal.split("::").peekable();
    while let Some(part) = parts.next() {
        let Some(rest) = mangled.strip_prefix(part) else {
            return false;
        };
        if parts.peek().is_none() {
            return rest.is_empty();
        }
        let Some(rest) = rest.strip_prefix("__") else {
            return false;
        };
        mangled = rest;
    }
    false
}

pub(super) fn bind_receiver_layout(
    specialized_meter: &str,
    receiver_type: &str,
    records: &[record_layout<'_>],
) -> Result<u8, error> {
    record_identifier(receiver_type)?;
    let layout = records
        .iter()
        .position(|record| {
            envelope_identity(record.name).is_some_and(|(base, argument)| {
                base == receiver_type && matches_mangled_name(specialized_meter, argument)
            })
        })
        .ok_or(error::unsupported)?;
    Ok(layout as u8)
}

impl validation_workspace<'_> {
    pub(super) fn denies_catalogue_reference(&self, line: &str) -> bool {
        if line.starts_with(['#', '@']) {
            return false;
        }
        if let Some((name, _)) = line
            .strip_prefix("const ")
            .and_then(|row| row.split_once(" = "))
        {
            return self.contracts_catalogue.denies_symbol(name);
        }
        // Scan application declarations and every instruction, including dead
        // rows. Literal text and source metadata do not name storage or code.
        let body = line.split_once(';').map_or(line, |(body, _)| body);
        self.contracts_catalogue.denies_symbol(body)
    }

    pub(super) fn validate_contract_records(&self) -> Result<(), error> {
        let records = self.plan.record_layouts();
        for (index, layout) in records.iter().enumerate() {
            let Some((base, argument)) = envelope_identity(layout.name) else {
                continue;
            };
            let meter = records
                .iter()
                .position(|record| record.name == argument)
                .ok_or(error::unsupported)?;
            let [field] = layout.field_ids() else {
                return Err(error::unsupported);
            };
            if self.plan.record_field_names()[usize::from(*field)] != "item"
                || layout.field_kind(*field) != Some(kind::record(meter as u8))
                || records.iter().any(|record| record.name == base)
                || self.plan.classes.is_class(meter as u8)
                || self.plan.classes.is_class(index as u8)
            {
                return Err(error::unsupported);
            }
        }
        Ok(())
    }
}
