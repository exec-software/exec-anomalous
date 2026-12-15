//! Byte-bound inert core catalogue for the bundled contracts profile.
//!
//! The retained SDK emits the catalogue in five ordered units. Their contents
//! are identical in the corpus edition and the independently compiled
//! contracts witness. Each pin covers complete rows, including the SDK's
//! source-line and annotation metadata. No application declaration is pinned.

use super::{error, trim};
use anomalous_program_manifest::sha256;

const preamble: &str = "# NIL Textual Module\nmodule root\n\n# String constants\n";
const sort_header: &str =
    "# declaration_line 24\nfunction nil__std__core__merge_sort_indices__i32(";

struct unit {
    bytes: usize,
    lines: usize,
    digest: [u8; 32],
}

// Compiler-emitted S1 through S33. App-owned constants stay in the plan.
const constants_unit: unit = unit {
    bytes: 1_202,
    lines: 33,
    digest: [
        0x31, 0x0b, 0x60, 0x00, 0x71, 0x5e, 0x8d, 0x68, 0x25, 0x69, 0x6f, 0xc9, 0xe0, 0x27, 0x5e,
        0x95, 0xbd, 0xca, 0x05, 0xbd, 0xc7, 0xfb, 0x9b, 0x2b, 0xb9, 0xee, 0x62, 0xea, 0x9b, 0x70,
        0x41, 0x73,
    ],
};

// Six nominal core structures. The surrounding section headers stay visible
// to the ordinary parser, which validates any application structures.
const records_unit: unit = unit {
    bytes: 777,
    lines: 41,
    digest: [
        0x3e, 0x68, 0xff, 0x1d, 0x19, 0x00, 0x5f, 0x9c, 0x89, 0xb8, 0x1c, 0xeb, 0xc7, 0xff, 0x08,
        0x8d, 0x5c, 0xa0, 0x86, 0x10, 0x09, 0x63, 0xc5, 0xc1, 0xc3, 0x03, 0x13, 0x0d, 0xe6, 0xe7,
        0x05, 0xe9,
    ],
};

// Exactly nine core enum declarations, including their nominal payloads.
const enums_unit: unit = unit {
    bytes: 774,
    lines: 52,
    digest: [
        0x34, 0x7d, 0x05, 0x83, 0x01, 0x2c, 0x04, 0xb2, 0x70, 0x2f, 0x20, 0xcc, 0xa3, 0xf5, 0xa8,
        0x41, 0x43, 0x54, 0x29, 0xce, 0x0d, 0x71, 0xc8, 0xb6, 0xec, 0x08, 0x9f, 0xc2, 0xa4, 0x0a,
        0xec, 0x57,
    ],
};

// 149 core functions, including the compiler's unqualified i32__to_text.
const functions_unit: unit = unit {
    bytes: 170_072,
    lines: 4_340,
    digest: [
        0x6f, 0xc2, 0x7a, 0x5c, 0x62, 0xbe, 0x42, 0xe5, 0x69, 0x8c, 0x21, 0x4a, 0xbb, 0x27, 0x11,
        0xe6, 0x5a, 0xa2, 0xe0, 0xf9, 0x97, 0xbd, 0xe2, 0x3d, 0x0f, 0xb5, 0x67, 0x58, 0x6c, 0xc8,
        0x59, 0xb6,
    ],
};

// Nine specialized sort helpers emitted after application definitions.
const sort_helpers_unit: unit = unit {
    bytes: 45_586,
    lines: 1_078,
    digest: [
        0x75, 0x2f, 0xdf, 0x17, 0xb9, 0x62, 0x56, 0xeb, 0x86, 0x6d, 0xeb, 0x0d, 0xa2, 0xbb, 0x69,
        0x0a, 0xd0, 0x81, 0x3d, 0xea, 0x36, 0x1a, 0x2a, 0xe7, 0x3b, 0x33, 0xdf, 0xc8, 0x20, 0x29,
        0x74, 0x45,
    ],
};

pub(super) struct catalogue {
    spans: [(usize, usize); 5],
}

impl catalogue {
    pub(super) const fn new() -> Self {
        Self { spans: [(0, 0); 5] }
    }

    pub(super) fn scan(text: &str) -> Result<Self, error> {
        let mut rows = input {
            remaining: text.strip_prefix(preamble).ok_or(error::unsupported)?,
            line: 4,
        };
        let constants = rows.verify(&constants_unit)?;
        rows.find_marker("# Struct definitions")?;
        let records = rows.verify(&records_unit)?;
        rows.find_marker("# Enum definitions")?;
        let enums = rows.verify(&enums_unit)?;
        let functions = rows.verify(&functions_unit)?;
        rows.find_sorts()?;
        let sorts = rows.verify(&sort_helpers_unit)?;
        Ok(Self {
            spans: [constants, records, enums, functions, sorts],
        })
    }

    pub(super) fn skip_line(&self, line: usize) -> bool {
        self.spans
            .iter()
            .any(|&(start, end)| (start..end).contains(&line))
    }

    pub(super) fn denies_symbol(&self, name: &str) -> bool {
        self.spans[0].1 != 0
            && name
                .split(|ch: char| {
                    !ch.is_ascii_alphanumeric() && !matches!(ch, '_' | ':' | '.' | '$')
                })
                .any(|part| {
                    part.starts_with("nil__std__core__")
                        || part.starts_with("nil::std::core::")
                        || part == "i32__to_text"
                        || part.strip_prefix('S').is_some_and(|number| {
                            !number.starts_with('0')
                                && number.bytes().all(|byte| byte.is_ascii_digit())
                                && number
                                    .parse::<u8>()
                                    .is_ok_and(|number| (1..=33).contains(&number))
                        })
                })
    }
}

struct input<'a> {
    remaining: &'a str,
    line: usize,
}

impl<'a> input<'a> {
    fn next_line(&mut self) -> Result<&'a str, error> {
        let (line, remaining) = self.remaining.split_once('\n').ok_or(error::unsupported)?;
        self.remaining = remaining;
        self.line += 1;
        Ok(line)
    }

    fn verify(&mut self, unit: &unit) -> Result<(usize, usize), error> {
        let (bytes, remaining) = self
            .remaining
            .split_at_checked(unit.bytes)
            .ok_or(error::unsupported)?;
        if sha256(bytes.as_bytes()) != unit.digest {
            return Err(error::unsupported);
        }
        let first = self.line;
        self.remaining = remaining;
        self.line += unit.lines;
        Ok((first, self.line))
    }

    fn find_marker(&mut self, marker: &str) -> Result<(), error> {
        while self.next_line()? != marker {}
        Ok(())
    }

    fn find_sorts(&mut self) -> Result<(), error> {
        let mut in_function = false;
        let mut after_function = false;
        loop {
            if after_function && self.remaining.starts_with(sort_header) {
                return Ok(());
            }
            let line = trim(self.next_line()?);
            if line.is_empty() {
                continue;
            }
            after_function = in_function && line == "end function";
            if after_function {
                in_function = false;
            } else if line.starts_with("function ") {
                in_function = true;
            }
        }
    }
}
