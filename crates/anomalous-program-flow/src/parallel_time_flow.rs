//! Inert time declarations and closed scalar worker validation for profile 43.

use super::{
    error, identifier, maximum_functions, maximum_parameters, operation, scalar_cast,
    signature_i64, signature_void, validation_workspace,
};

const _: () = assert!(maximum_functions <= u64::BITS as usize);

#[derive(Clone, Copy)]
pub(super) enum time_wrapper {
    now,
    sleep,
}

impl time_wrapper {
    pub(super) const fn annotation(self) -> &'static str {
        match self {
            Self::now => "@intrinsic(time.now)",
            Self::sleep => "@intrinsic(time.sleep)",
        }
    }

    pub(super) fn from_annotation(annotation: &str) -> Option<Self> {
        [Self::now, Self::sleep]
            .into_iter()
            .find(|wrapper| wrapper.annotation() == annotation)
    }

    pub(super) fn for_name(name: &str) -> Option<Self> {
        [Self::now, Self::sleep]
            .into_iter()
            .find(|wrapper| wrapper.valid_name(name))
    }

    fn valid_name(self, name: &str) -> bool {
        let suffix = match self {
            Self::now => "__matrix_now_milliseconds",
            Self::sleep => "__matrix_sleep_milliseconds",
        };
        name.strip_suffix(suffix)
            .is_some_and(|module| !module.is_empty())
            && identifier(name).is_ok()
    }

    pub(super) fn signature(self, parameters: &[(&str, &str)], result: &str) -> bool {
        match self {
            Self::now => parameters.is_empty() && result == "i64",
            Self::sleep => parameters == [("duration", "i64")] && result == "void",
        }
    }

    const fn header_suffix(self) -> &'static str {
        match self {
            Self::now => " -> i64:",
            Self::sleep => "(duration: i64) -> void:",
        }
    }

    const fn body(self) -> &'static [&'static [&'static str]] {
        match self {
            Self::now => &[
                &["INTEROP_CALL", "intrinsic", "time.now", "0", "i64"],
                &["RET"],
            ],
            Self::sleep => &[
                &["STORE_LOCAL", "duration"],
                &["LOAD_LOCAL", "duration"],
                &["CAST", "i64"],
                &["STORE_LOCAL", "duration"],
                &["LOAD_LOCAL", "duration"],
                &["INTEROP_CALL", "intrinsic", "time.sleep", "1", "void"],
                &["RET"],
            ],
        }
    }
}

pub(super) struct pending_wrapper<'a> {
    wrapper: time_wrapper,
    row: usize,
    name: &'a str,
}

impl<'a> pending_wrapper<'a> {
    pub(super) const fn new(wrapper: time_wrapper) -> Self {
        Self {
            wrapper,
            row: 0,
            name: "",
        }
    }

    pub(super) fn consume(&mut self, line: &'a str) -> Result<bool, error> {
        match self.row {
            0 if line == "# declaration_line 0" => {}
            0 => return Err(error::unsupported),
            1 => {
                let name = line
                    .strip_prefix("function ")
                    .and_then(|header| header.strip_suffix(self.wrapper.header_suffix()))
                    .filter(|name| self.wrapper.valid_name(name))
                    .ok_or(error::unsupported)?;
                self.name = name;
            }
            row => {
                if let Some(expected) = self.wrapper.body().get(row - 2) {
                    if !line.split_ascii_whitespace().eq(expected.iter().copied()) {
                        return Err(error::unsupported);
                    }
                } else {
                    return if line == "end function" {
                        Ok(true)
                    } else {
                        Err(error::unsupported)
                    };
                }
            }
        }
        self.row += 1;
        Ok(false)
    }
}

pub(super) struct time_wrappers<'a> {
    names: [Option<&'a str>; 2],
}

impl<'a> time_wrappers<'a> {
    pub(super) const fn new() -> Self {
        Self { names: [None; 2] }
    }

    pub(super) fn register(&mut self, pending: &pending_wrapper<'a>) -> Result<(), error> {
        let slot = &mut self.names[pending.wrapper as usize];
        if slot.is_some() {
            return Err(error::unsupported);
        }
        *slot = Some(pending.name);
        Ok(())
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.names
            .iter()
            .flatten()
            .any(|registered| *registered == name)
    }
}

impl validation_workspace<'_> {
    pub(super) fn validate_parallel_workers(&self) -> Result<(), error> {
        let mut pending = 0u64;
        for instruction in self.plan.instructions() {
            if let operation::parallel_map(worker) = instruction.operation {
                let candidate = self.plan.functions.get(worker).ok_or(error::unsupported)?;
                if candidate.parameter_count != 1
                    || candidate.signature_types[0] != signature_i64
                    || candidate.signature_types[maximum_parameters] != signature_i64
                {
                    return Err(error::unsupported);
                }
                pending |= 1 << worker;
            }
        }
        let mut checked = 0u64;
        while pending != 0 {
            let index = pending.trailing_zeros() as usize;
            let bit = 1 << index;
            pending &= !bit;
            checked |= bit;

            let function = &self.plan.functions[index];
            if !matches!(
                function.signature_types[maximum_parameters],
                signature_i64 | signature_void
            ) || function.signature_types[..function.parameter_count]
                .iter()
                .any(|kind| *kind != signature_i64)
            {
                return Err(error::unsupported);
            }
            // Executable reachability does not relax worker isolation.
            for instruction in &self.plan.instructions[function.start..function.end] {
                match instruction.operation {
                    operation::call(target) => pending |= (1 << target) & !checked,
                    operation::integer(_)
                    | operation::load(_)
                    | operation::store(_)
                    | operation::scalar_cast(scalar_cast::integer32 | scalar_cast::integer64)
                    | operation::cast(_)
                    | operation::negate(_)
                    | operation::binary { .. }
                    | operation::compare(_)
                    | operation::not
                    | operation::pop
                    | operation::nop
                    | operation::label
                    | operation::jump(_)
                    | operation::branch { .. }
                    | operation::ret => {}
                    _ => return Err(error::unsupported),
                }
            }
        }
        Ok(())
    }
}
