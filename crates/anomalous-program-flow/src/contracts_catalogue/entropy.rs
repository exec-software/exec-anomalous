//! Byte-verified stock regions for the bundled entropy edition.

use super::{catalogue, error, input, unit};

const prefix: unit = unit {
    bytes: 176_545,
    lines: 4_599,
    digest: [
        0x98, 0x8f, 0x69, 0x66, 0xeb, 0x76, 0x2e, 0xfd, 0x06, 0x2a, 0xbc, 0x3f, 0xc7, 0xf0, 0x23,
        0x2f, 0x0b, 0x8e, 0x41, 0xe6, 0xe4, 0x59, 0x60, 0xd4, 0x41, 0x1c, 0xec, 0x4a, 0xca, 0xde,
        0x12, 0xa5,
    ],
};

const suffix_header: &str =
    "\n@intrinsic(\"random.hex\")\n# declaration_line 49\nfunction nil__std__security__random_hex(";
const suffix: unit = unit {
    bytes: 177_803,
    lines: 4_370,
    digest: [
        0x2e, 0xea, 0x0c, 0x1f, 0x96, 0xa8, 0x96, 0x9b, 0x52, 0x73, 0x8d, 0xe7, 0x6f, 0x8b, 0x44,
        0x74, 0x57, 0x7b, 0x99, 0x60, 0xef, 0x0c, 0xc7, 0xcf, 0xea, 0xe0, 0x18, 0x13, 0x09, 0xc2,
        0x7d, 0x3b,
    ],
};

pub(super) const result_names: &[&str] = &[
    crate::bundled_entropy::text_result,
    crate::choice_records::i64_result_schema,
];

pub(super) const wrapper_symbols: &[&str] = &[
    "nil__std__security__random_hex",
    "nil__std__security__random_bytes",
    "nil__std__security__random_below",
    "nil__std__text__length",
    "nil__std__text__byte_at",
];

// Both constant rows and section markers remain visible. The live Result
// schemas occupy two consecutive declarations in the checked SDK enum table.
const live_prefix: &[(usize, usize)] = &[(4, 5), (37, 38), (55, 56), (102, 103), (135, 144)];
// Preserve complete function declarations after their verified annotation
// lines. These offsets are relative to the first line of the verified suffix.
const live_suffix: &[(usize, usize)] =
    &[(2, 12), (14, 24), (26, 36), (2_895, 2_904), (3_146, 3_158)];
const operation_rows: &[usize] = &[9, 21, 33, 2_899, 3_155];

pub(super) struct layout {
    tail: usize,
}

impl layout {
    pub(super) fn keep_line(&self, line: usize) -> bool {
        if let Some(line) = line.checked_sub(self.tail) {
            live_suffix
                .iter()
                .any(|&(start, end)| (start..end).contains(&line))
        } else {
            live_prefix
                .iter()
                .any(|&(start, end)| (start..end).contains(&line))
        }
    }

    pub(super) fn operation_line(&self, line: usize) -> bool {
        line.checked_sub(self.tail)
            .is_some_and(|relative| operation_rows.contains(&relative))
    }
}

pub(super) fn scan(text: &str) -> Result<catalogue<'_>, error> {
    let mut rows = input {
        remaining: text,
        line: 0,
    };
    let mut result = catalogue::new();
    let (_, prefix_end) = rows.verify(&prefix)?;
    // Let the module and constant section establish the ordinary parser
    // state before the first verified inert line.
    result.spans[0] = (4, prefix_end);
    rows.find_after_function(suffix_header)?;
    let (tail, end) = rows.verify(&suffix)?;
    result.spans[1] = (tail, end);
    result.entropy = Some(layout { tail });
    Ok(result)
}
