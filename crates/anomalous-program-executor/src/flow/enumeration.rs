//! Immutable nominal enum values in bounded operands, locals and record cells.
//! A batch result retains the original nominal record-array handle.
//! A nested option retains one extra tag and shares the same inline payload
//! slot for its terminal record handle or admitted desktop text.

use super::{array_handle, error, kind, program, record_handle, text_span, value, value_kind};
use anomalous_program_flow::enum_variant;

#[derive(Clone, Copy)]
enum enum_payload<'a> {
    integer(i64),
    text(&'a str),
    computed_text(text_span),
    record(record_handle),
    record_array(array_handle),
    boolean(bool),
}

#[derive(Clone, Copy)]
struct enum_tag {
    layout: u8,
    variant: u8,
}

impl enum_tag {
    fn declaration<'p, 'a>(self, program: &'p program<'a>) -> Result<&'p enum_variant<'a>, error> {
        program
            .enum_layouts()
            .get(usize::from(self.layout))
            .and_then(|layout| layout.variants().get(usize::from(self.variant)))
            .ok_or(error::invalid_state)
    }

    fn payload_kind(self, program: &program<'_>) -> Result<Option<kind>, error> {
        Ok(self.declaration(program)?.payload_kind)
    }
}

#[derive(Clone, Copy)]
pub(super) struct enum_value<'a> {
    tag: enum_tag,
    nested: Option<enum_tag>,
    payload: Option<enum_payload<'a>>,
}

impl<'a> enum_value<'a> {
    pub(super) fn new(
        program: &program<'_>,
        layout: u8,
        variant: u8,
        payload: Option<value<'a>>,
    ) -> Result<Self, error> {
        let item = Self::pack(enum_tag { layout, variant }, payload)?;
        item.validate(program)?;
        Ok(item)
    }

    fn pack(tag: enum_tag, payload: Option<value<'a>>) -> Result<Self, error> {
        let mut nested = None;
        let payload = match payload {
            None => None,
            Some(value::integer(number)) => Some(enum_payload::integer(number)),
            Some(value::boolean(flag)) => Some(enum_payload::boolean(flag)),
            Some(value::text(escaped)) => Some(enum_payload::text(escaped)),
            Some(value::computed_text(span)) => Some(enum_payload::computed_text(span)),
            Some(value::record(handle)) => Some(enum_payload::record(handle)),
            Some(value::array(handle)) if matches!(handle.kind(), kind::array_record(_)) => {
                Some(enum_payload::record_array(handle))
            }
            Some(value::enumeration(item)) if item.nested.is_none() => {
                nested = Some(item.tag);
                item.payload
            }
            Some(_) => return Err(error::invalid_state),
        };
        Ok(Self {
            tag,
            nested,
            payload,
        })
    }

    pub(super) const fn layout(self) -> u8 {
        self.tag.layout
    }

    pub(super) fn validate(self, program: &program<'_>) -> Result<Option<value<'a>>, error> {
        let leaf = self.payload.map(|payload| match payload {
            enum_payload::integer(number) => value::integer(number),
            enum_payload::boolean(flag) => value::boolean(flag),
            enum_payload::text(escaped) => value::text(escaped),
            enum_payload::computed_text(span) => value::computed_text(span),
            enum_payload::record(handle) => value::record(handle),
            enum_payload::record_array(handle) => value::array(handle),
        });
        let payload = if let Some(tag) = self.nested {
            // The inner and outer declarations must both match. Only the
            // desktop schema admits a nested Option<text>.
            match leaf {
                None | Some(value::record(_)) => {}
                #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                Some(value::text(_) | value::computed_text(_)) => {}
                _ => return Err(error::invalid_state),
            }
            if tag.payload_kind(program)? != leaf.map(value_kind) {
                return Err(error::invalid_state);
            }
            Some(value::enumeration(Self {
                tag,
                nested: None,
                payload: self.payload,
            }))
        } else {
            leaf
        };
        if self.tag.payload_kind(program)? != payload.map(value_kind) {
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
        if self.layout() != layout {
            return Err(error::invalid_state);
        }
        enum_tag { layout, variant }.payload_kind(program)?;
        Ok(self.tag.variant == variant)
    }

    pub(super) fn unwrap(
        self,
        program: &program<'_>,
        layout: u8,
        expected: Option<kind>,
    ) -> Result<Option<value<'a>>, error> {
        let payload = self.validate(program)?;
        if self.layout() != layout {
            return Err(error::invalid_state);
        }
        // Nominal CFG joins deliberately retain all variants of this enum.
        // The runtime checks the active variant's exact extraction type.
        if payload.map(value_kind) != expected {
            return Err(error::enum_shape);
        }
        Ok(payload)
    }

    #[cfg(not(target_os = "none"))]
    pub(super) fn unwrap_integer(
        self,
        program: &program<'_>,
        layout: u8,
        narrow: bool,
    ) -> Result<value<'a>, error> {
        let payload = self.unwrap(program, layout, Some(kind::integer))?;
        if self.tag.declaration(program)?.integer32_payload != narrow {
            return Err(error::enum_shape);
        }
        payload.ok_or(error::enum_shape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_a_second_nested_enum_refuses_instead_of_discarding_the_inner_tag() {
        let unit = enum_value::pack(
            enum_tag {
                layout: 0,
                variant: 1,
            },
            None,
        )
        .unwrap();
        let nested = enum_value::pack(
            enum_tag {
                layout: 1,
                variant: 0,
            },
            Some(value::enumeration(unit)),
        )
        .unwrap();
        let stored = nested.nested.unwrap();
        assert_eq!((stored.layout, stored.variant), (0, 1));
        assert!(matches!(
            enum_value::pack(
                enum_tag {
                    layout: 2,
                    variant: 0,
                },
                Some(value::enumeration(nested)),
            ),
            Err(error::invalid_state)
        ));
    }
}
