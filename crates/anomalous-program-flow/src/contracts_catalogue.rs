//! Byte-bound inert core catalogue for the bundled contracts profile.
//!
//! Each pin covers complete SDK rows, including annotation and source-line
//! metadata. Application declarations stay in the ordinary validator.

use super::{error, record_identifier, trim};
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

// The bundled-map compiler inserts its live Option schemas between these two
// groups. Their variable nominal names and payloads stay in the parsed plan.
const first_enums_unit: unit = unit {
    bytes: 468,
    lines: 32,
    digest: [
        0x88, 0x04, 0xd0, 0x28, 0x80, 0x3c, 0x8c, 0x82, 0x66, 0x75, 0x6e, 0x3a, 0x10, 0xbe, 0xa5,
        0xd3, 0x77, 0xd6, 0x77, 0x5a, 0x76, 0x1a, 0x8e, 0x8d, 0x21, 0x29, 0x06, 0xc0, 0x6e, 0x3f,
        0x5e, 0x3f,
    ],
};

const last_enums_unit: unit = unit {
    bytes: 306,
    lines: 20,
    digest: [
        0xe1, 0xcb, 0xd8, 0x11, 0x92, 0x15, 0x5c, 0x4b, 0x5c, 0xda, 0x32, 0x0e, 0xb4, 0x89, 0xf6,
        0x92, 0xd5, 0xaf, 0x95, 0xb3, 0x0b, 0xdd, 0x1e, 0xee, 0xdd, 0xc2, 0x13, 0x3d, 0x8d, 0xa4,
        0x77, 0xe6,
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

// Stock array intrinsics and range functions. The exact stock declarations
// have no labels and do not share names with the executable specializations.
const collections_unit: unit = unit {
    bytes: 5_133,
    lines: 150,
    digest: [
        0xb6, 0x3d, 0x5b, 0x32, 0x2b, 0x1c, 0x85, 0x5a, 0x0a, 0xa9, 0x61, 0xd0, 0xe9, 0x73, 0x1b,
        0x72, 0x5f, 0x15, 0x8d, 0xdb, 0x96, 0xfd, 0xf4, 0x71, 0x4a, 0x22, 0x00, 0x3f, 0x16, 0xaf,
        0xdd, 0x2a,
    ],
};

const collections_symbols: &[&str] = &[
    "nil__std__collections__new_f32",
    "nil__std__collections__new_u8",
    "nil__std__collections__get_u8",
    "nil__std__collections__set_u8",
    "nil__std__collections__get_f32",
    "nil__std__collections__set_f32",
    "nil__std__collections__range",
    "nil__std__collections__range_step",
    "nil::std::collections::range",
];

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

pub(super) struct catalogue<'a> {
    spans: [(usize, usize); 7],
    live_options: [Option<&'a str>; 2],
}

impl<'a> catalogue<'a> {
    pub(super) const fn new() -> Self {
        Self {
            spans: [(0, 0); 7],
            live_options: [None; 2],
        }
    }

    pub(super) fn scan(text: &'a str) -> Result<Self, error> {
        Self::scan_edition(text, false)
    }

    pub(super) fn scan_map(text: &'a str) -> Result<Self, error> {
        Self::scan_edition(text, true)
    }

    fn scan_edition(text: &'a str, with_map: bool) -> Result<Self, error> {
        let mut result = Self::new();
        let mut rows = input {
            remaining: text.strip_prefix(preamble).ok_or(error::unsupported)?,
            line: 4,
        };
        result.spans[0] = rows.verify(&constants_unit)?;
        rows.find_marker("# Struct definitions")?;
        result.spans[1] = rows.verify(&records_unit)?;
        rows.find_marker("# Enum definitions")?;
        if with_map {
            result.spans[2] = rows.verify(&first_enums_unit)?;
            result.live_options = rows.live_options()?.map(Some);
            result.spans[3] = rows.verify(&last_enums_unit)?;
        } else {
            result.spans[2] = rows.verify(&enums_unit)?;
        }
        result.spans[4] = rows.verify(&functions_unit)?;
        if with_map {
            result.spans[5] = rows.verify(&collections_unit)?;
        }
        rows.find_sorts()?;
        result.spans[6] = rows.verify(&sort_helpers_unit)?;
        Ok(result)
    }

    pub(super) fn skip_line(&self, line: usize) -> bool {
        self.spans
            .iter()
            .any(|&(start, end)| (start..end).contains(&line))
    }

    pub(super) fn denies_symbol(&self, mut text: &str) -> bool {
        if self.spans[0].1 == 0 {
            return false;
        }
        let separator =
            |ch: char| !ch.is_ascii_alphanumeric() && !matches!(ch, '_' | ':' | '.' | '$');
        loop {
            text = text.trim_start_matches(separator);
            if text.is_empty() {
                return false;
            }
            if let Some(rest) = self.live_options.iter().flatten().find_map(|option| {
                text.strip_prefix(*option).filter(|rest| {
                    rest.as_bytes()
                        .first()
                        .is_none_or(|byte| matches!(*byte, b' ' | b'\t' | b')' | b',' | b'>'))
                        || (*rest == ":")
                })
            }) {
                text = rest;
                continue;
            }
            let end = text.find(separator).unwrap_or(text.len());
            let (part, rest) = text.split_at(end);
            if part.starts_with("nil__std__core__")
                || part.starts_with("nil::std::core::")
                || part == "i32__to_text"
                || (self.live_options[0].is_some() && collections_symbols.contains(&part))
                || part.strip_prefix('S').is_some_and(|number| {
                    !number.starts_with('0')
                        && number.bytes().all(|byte| byte.is_ascii_digit())
                        && number
                            .parse::<u8>()
                            .is_ok_and(|number| (1..=33).contains(&number))
                })
            {
                return true;
            }
            text = rest;
        }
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

    fn option(&mut self) -> Result<(&'a str, &'a str), error> {
        let name = self
            .next_line()?
            .strip_prefix("enum ")
            .ok_or(error::unsupported)?;
        let payload = self
            .next_line()?
            .strip_prefix("    Some: ")
            .ok_or(error::unsupported)?;
        if self.next_line()? != "    None"
            || self.next_line()? != "end enum"
            || !self.next_line()?.is_empty()
        {
            return Err(error::unsupported);
        }
        Ok((name, payload))
    }

    fn live_options(&mut self) -> Result<[&'a str; 2], error> {
        let (item_option, item) = self.option()?;
        let (alias, alias_item) = self.option()?;
        let (entry_option, entry) = self.option()?;
        let book = item.strip_suffix("::Item").ok_or(error::unsupported)?;
        record_identifier(book)?;
        let alias = alias
            .strip_prefix(book)
            .and_then(|rest| rest.strip_prefix("::Option_"))
            .and_then(|rest| rest.strip_suffix('_'))
            .ok_or(error::unsupported)?;
        if option_payload(item_option) != Some(item)
            || alias_item != item
            || !matches_mangled_item(alias, item)
            || option_payload(entry_option) != Some(entry)
            || entry
                .strip_prefix("nil::std::collections::map_entry<text,")
                .and_then(|rest| rest.strip_suffix('>'))
                != Some(item)
        {
            return Err(error::unsupported);
        }
        Ok([item_option, entry_option])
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

fn option_payload(name: &str) -> Option<&str> {
    name.strip_prefix("nil::std::core::Option<")?
        .strip_suffix('>')
}

fn matches_mangled_item(mut alias: &str, item: &str) -> bool {
    let mut components = item.split("::").peekable();
    while let Some(component) = components.next() {
        let Some(rest) = alias.strip_prefix(component) else {
            return false;
        };
        if components.peek().is_none() {
            return rest.is_empty();
        }
        let Some(rest) = rest.strip_prefix("__") else {
            return false;
        };
        alias = rest;
    }
    false
}
