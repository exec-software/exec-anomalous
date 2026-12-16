use super::{error, flow_state, label, label_slots, maximum_instructions, validation_block_slots};

pub(super) struct reference_tables<'a> {
    pub(super) references: [(&'a str, usize); maximum_instructions],
    pub(super) labels: [label<'a>; label_slots],
}

impl reference_tables<'_> {
    const fn new() -> Self {
        Self {
            references: [("", 0); maximum_instructions],
            labels: [label {
                name: "",
                target: 0,
                owner: 0,
            }; label_slots],
        }
    }
}

type block_states = [flow_state; validation_block_slots];

// Symbol names are needed only while parsing and resolving control flow.
// Once targets are bound, the desktop guest can reuse that storage for CFG
// states. Keep both legacy tables in builds without the guest space limit.
#[allow(
    clippy::large_enum_variant,
    reason = "reuse caller storage without a heap"
)]
pub(super) enum validation_scratch<'a> {
    parsing(reference_tables<'a>),
    checking(block_states),
}

impl<'a> validation_scratch<'a> {
    pub(super) const fn new() -> Self {
        Self::parsing(reference_tables::new())
    }

    pub(super) fn begin_parsing(&mut self) {
        if !matches!(self, Self::parsing(_)) {
            *self = Self::parsing(reference_tables::new());
        }
    }

    pub(super) fn begin_checking(&mut self) {
        *self = Self::checking([flow_state::empty(); validation_block_slots]);
    }

    pub(super) fn tables(&self) -> Result<&reference_tables<'a>, error> {
        match self {
            Self::parsing(tables) => Ok(tables),
            Self::checking(_) => Err(error::syntax),
        }
    }

    pub(super) fn tables_mut(&mut self) -> Result<&mut reference_tables<'a>, error> {
        match self {
            Self::parsing(tables) => Ok(tables),
            Self::checking(_) => Err(error::syntax),
        }
    }

    pub(super) fn states(&mut self) -> Result<&mut block_states, error> {
        match self {
            Self::checking(states) => Ok(states),
            Self::parsing(_) => Err(error::syntax),
        }
    }
}
