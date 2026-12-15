//! Explicit host admission for the bundled text-keyed nominal map slice.

use crate::{
    admit_with_limit, admitted_program, bundled_contracts, choice_records::choice, edition_syntax,
    encode_plan, enum_layout, error, kind, maximum_name_bytes, parse_profile, record_identifier,
    record_layout, validation_purpose, validation_workspace,
};

pub use crate::bundled_contracts::maximum_decoded_bytes;
pub const derivation_profile: u32 = 47;
pub const maximum_edition_bytes: usize = 248 * 1024;
pub const maximum_image_bytes: usize = crate::image_header_bytes
    + crate::manifest_header_bytes
    + crate::maximum_intent_bytes
    + maximum_edition_bytes;

const option_prefix: &str = "nil::std::core::Option<";

pub(super) fn parse<'a>(
    edition: &'a [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
) -> Result<(), error> {
    if edition.len() > crate::maximum_edition_bytes
        && edition.len() <= maximum_edition_bytes
        && edition.starts_with(b"# NIL Textual Module\n")
    {
        let candidate = workspace.parse_with_syntax(
            edition,
            parse_profile::choice_records,
            purpose,
            edition_syntax::text_bundled_stdlib_map,
        );
        if candidate != Err(error::edition) {
            return candidate;
        }
    }
    bundled_contracts::parse(edition, scratch, workspace, purpose)
}

/// Validate an edition and derive an image bound to its exact source bytes.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    parse(edition, scratch, workspace, validation_purpose::production)?;
    encode_plan(edition, output, &workspace.plan, derivation_profile)
}

/// Recheck the tagged edition and its required services against the caller's ceiling.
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

fn item_name(name: &str) -> bool {
    name.ends_with("::Item") && record_identifier(name).is_ok()
}

fn type_argument<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    name.strip_prefix(prefix)?.strip_suffix('>')
}

fn entry_item(name: &str) -> Option<&str> {
    let item = type_argument(name, "nil::std::collections::map_entry<text,")?;
    item_name(item).then_some(item)
}

#[derive(Clone, Copy)]
enum map_shape<'a> {
    entry(&'a str),
    vector { entry: &'a str, item: &'a str },
    map(&'a str),
}

fn shape(name: &str) -> Option<map_shape<'_>> {
    if let Some(item) = entry_item(name) {
        return Some(map_shape::entry(item));
    }
    if let Some(entry) = type_argument(name, "nil::std::collections::vec<") {
        return entry_item(entry).map(|item| map_shape::vector { entry, item });
    }
    let item = type_argument(name, "nil::std::collections::map<text,")?;
    item_name(item).then_some(map_shape::map(item))
}

pub(super) fn nominal_base(name: &str) -> Result<Option<&str>, error> {
    if shape(name).is_none() {
        return Ok(None);
    }
    if name.len() > maximum_name_bytes {
        return Err(error::limit);
    }
    Ok(name.split_once('<').map(|(base, _)| base))
}

pub(super) fn option_payload(name: &str) -> Option<&str> {
    let payload = type_argument(name, option_prefix)?;
    (item_name(payload) || entry_item(payload).is_some()).then_some(payload)
}

fn alias_matches(name: &str, item: &str) -> bool {
    let Some(book) = item.strip_suffix("::Item") else {
        return false;
    };
    let Some(mangled) = name
        .strip_prefix(book)
        .and_then(|suffix| suffix.strip_prefix("::Option_"))
        .and_then(|suffix| suffix.strip_suffix('_'))
    else {
        return false;
    };
    bundled_contracts::matches_mangled_name(mangled, item)
}

pub(super) fn alias_choice<'a>(name: &str, records: &[record_layout<'a>]) -> Option<choice<'a>> {
    records
        .iter()
        .find(|layout| item_name(layout.name) && alias_matches(name, layout.name))
        .map(|layout| choice::option(layout.name))
}

pub(super) fn map_choice<'a>(layout: &enum_layout<'a>) -> Option<choice<'a>> {
    let choice::option(payload) = layout.choice? else {
        return None;
    };
    (option_payload(layout.name) == Some(payload) || alias_matches(layout.name, payload))
        .then_some(choice::option(payload))
}

pub(super) fn allows_tag(layout: &enum_layout<'_>, tag: &str) -> bool {
    let Some(choice::option(payload)) = map_choice(layout) else {
        return false;
    };
    tag == layout.name && alias_matches(layout.name, payload)
}

pub(super) fn composite_operand(fields: &[&str], index: usize) -> bool {
    let position_allowed = match fields[0] {
        "NEW_STRUCT" => index == 1,
        "NEW_ARRAY_LITERAL" => index == 2 && entry_item(fields[index]).is_some(),
        "NEW_VARIANT" => matches!(index, 3 | 4),
        "IS_VARIANT" | "UNWRAP_VARIANT" => matches!(index, 2 | 3),
        _ => false,
    };
    position_allowed && (shape(fields[index]).is_some() || option_payload(fields[index]).is_some())
}

pub(super) fn map_field(record: &str, field: &str, field_type: &str) -> bool {
    match (shape(record), field) {
        (Some(map_shape::entry(_)), "key") => field_type == "text",
        (Some(map_shape::entry(item)), "value") => field_type == item,
        (Some(map_shape::vector { entry, .. }), "items") => {
            type_argument(field_type, "array<") == Some(entry)
        }
        (Some(map_shape::vector { .. }), "length_cell") => field_type == "array<i32>",
        (Some(map_shape::map(item)), "entries") => {
            matches!(shape(field_type), Some(map_shape::vector { item: target, .. }) if item == target)
        }
        _ => false,
    }
}

impl validation_workspace<'_> {
    pub(super) fn map_field_kind(
        &self,
        record: &str,
        field: &str,
        field_type: &str,
    ) -> Result<Option<kind>, error> {
        if !map_field(record, field, field_type) {
            return Ok(None);
        }
        let value = match field {
            "key" => kind::text,
            "length_cell" => kind::array_integer32,
            "items" => {
                let entry = type_argument(field_type, "array<").ok_or(error::unsupported)?;
                kind::array_record(self.record_index(entry)?)
            }
            _ => kind::record(self.record_index(field_type)?),
        };
        Ok(Some(value))
    }

    pub(super) fn map_entry_layout(&self, layout: u8) -> bool {
        self.plan
            .record_layouts()
            .get(usize::from(layout))
            .is_some_and(|record| entry_item(record.name).is_some())
    }

    pub(super) fn validate_map_records(&self) -> Result<(), error> {
        let records = self.plan.record_layouts();
        let mut types = &self.record_field_types[..self.plan.declared_field_count];
        for (index, record) in records.iter().enumerate() {
            let (fields, tail) = types.split_at(record.field_ids().len());
            types = tail;
            let Some(shape) = shape(record.name) else {
                if alias_choice(record.name, records).is_some() {
                    return Err(error::unsupported);
                }
                continue;
            };
            let (item, names): (&str, &[&str]) = match shape {
                map_shape::entry(item) => (item, &["key", "value"]),
                map_shape::vector { item, .. } => (item, &["items", "length_cell"]),
                map_shape::map(item) => (item, &["entries"]),
            };
            let field_names = self.plan.record_field_names();
            if record
                .field_ids()
                .iter()
                .map(|id| field_names[usize::from(*id)])
                .ne(names.iter().copied())
                || names
                    .iter()
                    .zip(fields)
                    .any(|(name, type_name)| !map_field(record.name, name, type_name))
                || self.plan.classes.is_class(index as u8)
            {
                return Err(error::unsupported);
            }
            let item = self.record_index(item)?;
            let item_record = &records[usize::from(item)];
            if self.plan.classes.is_class(item)
                || item_record
                    .field_ids()
                    .iter()
                    .map(|id| field_names[usize::from(*id)])
                    .ne(["sku", "quantity"])
                || item_record.field_kinds() != [kind::text, kind::integer]
            {
                return Err(error::unsupported);
            }
        }
        for layout in self.plan.enum_layouts() {
            if map_choice(layout).is_some()
                && layout
                    .variants()
                    .iter()
                    .map(|variant| variant.name)
                    .ne(["Some", "None"])
            {
                return Err(error::unsupported);
            }
        }
        Ok(())
    }
}
