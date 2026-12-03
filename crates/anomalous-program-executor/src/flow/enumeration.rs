//! Immutable nominal enum values. Payloads retain literal borrows and existing
//! text or record handles inline in bounded operands, locals and record cells.

use super::{error, kind, program, record_handle, text_span, value, value_kind};

#[derive(Clone, Copy)]
enum enum_payload<'a> {
    integer(i64),
    text(&'a str),
    computed_text(text_span),
    record(record_handle),
}

#[derive(Clone, Copy)]
pub(super) struct enum_value<'a> {
    layout: u8,
    variant: u8,
    payload: Option<enum_payload<'a>>,
}

impl<'a> enum_value<'a> {
    pub(super) fn new(
        program: &program<'_>,
        layout: u8,
        variant: u8,
        payload: Option<value<'a>>,
    ) -> Result<Self, error> {
        let payload = match payload {
            None => None,
            Some(value::integer(number)) => Some(enum_payload::integer(number)),
            Some(value::text(escaped)) => Some(enum_payload::text(escaped)),
            Some(value::computed_text(span)) => Some(enum_payload::computed_text(span)),
            Some(value::record(handle)) => Some(enum_payload::record(handle)),
            Some(_) => return Err(error::invalid_state),
        };
        let item = Self {
            layout,
            variant,
            payload,
        };
        item.validate(program)?;
        Ok(item)
    }

    pub(super) const fn layout(self) -> u8 {
        self.layout
    }

    pub(super) fn validate(self, program: &program<'_>) -> Result<Option<value<'a>>, error> {
        let declared = program
            .enum_layouts()
            .get(usize::from(self.layout))
            .and_then(|layout| layout.variants().get(usize::from(self.variant)))
            .ok_or(error::invalid_state)?;
        let payload = self.payload.map(|payload| match payload {
            enum_payload::integer(number) => value::integer(number),
            enum_payload::text(escaped) => value::text(escaped),
            enum_payload::computed_text(span) => value::computed_text(span),
            enum_payload::record(handle) => value::record(handle),
        });
        if declared.payload_kind != payload.map(value_kind) {
            return Err(error::invalid_state);
        }
        Ok(payload)
    }

    pub(super) fn matches(
        self,
        program: &program<'_>,
        layout: u8,
        variant: u8,
    ) -> Result<bool, error> {
        self.validate(program)?;
        if self.layout != layout
            || program
                .enum_layouts()
                .get(usize::from(layout))
                .and_then(|layout| layout.variants().get(usize::from(variant)))
                .is_none()
        {
            return Err(error::invalid_state);
        }
        Ok(self.variant == variant)
    }

    pub(super) fn unwrap(
        self,
        program: &program<'_>,
        layout: u8,
        expected: Option<kind>,
    ) -> Result<Option<value<'a>>, error> {
        let payload = self.validate(program)?;
        if self.layout != layout {
            return Err(error::invalid_state);
        }
        // Nominal CFG joins deliberately retain all variants of this enum.
        // The runtime checks the active variant's exact extraction type.
        if payload.map(value_kind) != expected {
            return Err(error::enum_shape);
        }
        Ok(payload)
    }
}
