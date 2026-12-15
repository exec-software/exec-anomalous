//! Exact SDK catalogue sections used by the bundled file-time edition.

use super::{catalogue, constants_unit, error, input, unit};

const stock_header: &str = "const S37 = \"File not found or access denied: \"\n";
const suffix_header: &str =
    "\n@intrinsic(\"file.exists\")\n# declaration_line 15\nfunction nil__std__io__exists(";

const stock: unit = unit {
    bytes: 172_562,
    lines: 4_469,
    digest: [
        0x6b, 0x8f, 0xe7, 0xda, 0x54, 0x3a, 0x14, 0x98, 0x22, 0x3e, 0xbe, 0xf5, 0xaa, 0x01, 0xe3,
        0x84, 0x82, 0x55, 0x9e, 0xa8, 0xf1, 0x58, 0xa0, 0xb1, 0xc5, 0x82, 0x6e, 0xc4, 0xc8, 0x48,
        0x71, 0xce,
    ],
};

// Referencing the typed boolean branches moves their live Result before
// the dormant file-handle and i32 layouts in the SDK enum table.
const stock_bool_first: unit = unit {
    bytes: stock.bytes,
    lines: stock.lines,
    digest: [
        0x44, 0x2b, 0x5b, 0xa3, 0x49, 0x4a, 0x84, 0x97, 0xae, 0xc6, 0xc3, 0x70, 0x0a, 0x25, 0x61,
        0x38, 0xec, 0x6e, 0xd3, 0x91, 0x17, 0xe4, 0x39, 0x8e, 0x78, 0x66, 0x05, 0x71, 0x77, 0x53,
        0x40, 0xf3,
    ],
};

const suffix: unit = unit {
    bytes: 71_795,
    lines: 1_738,
    digest: [
        0x4b, 0xb0, 0xe2, 0xa5, 0x33, 0x70, 0x2a, 0x63, 0x47, 0x80, 0x2a, 0xa6, 0x0e, 0x46, 0xb7,
        0x95, 0xcd, 0xe7, 0x51, 0x59, 0x57, 0x21, 0xbe, 0xa5, 0xb1, 0x69, 0x01, 0x37, 0xf9, 0xda,
        0xda, 0x34,
    ],
};

pub(super) const result_names: &[&str] = &[
    crate::choice_records::i64_result_schema,
    crate::choice_records::bool_result_schema,
];

pub(super) const wrapper_symbols: &[&str] = &[
    "nil__std__io__modified_at",
    "nil__std__io__size",
    "nil__std__io__write_text",
    "nil__std__io__delete",
];

// Leave the section markers and the two complete Result layouts visible.
const live_stock: &[(usize, usize)] = &[(17, 18), (66, 67), (99, 103)];
// Leave four whole function declarations after their checked annotations.
const live_suffix: &[(usize, usize)] = &[(43, 52), (92, 99), (123, 130), (132, 139)];
const operation_rows: &[usize] = &[49, 96, 127, 136];

pub(super) struct layout {
    stock: usize,
    bool_result: usize,
    tail: usize,
}

impl layout {
    pub(super) fn keep_line(&self, line: usize) -> bool {
        if let Some(relative) = line.checked_sub(self.tail) {
            live_suffix
                .iter()
                .any(|&(start, end)| (start..end).contains(&relative))
        } else if let Some(relative) = line.checked_sub(self.stock) {
            (self.bool_result..self.bool_result + 4).contains(&relative)
                || live_stock
                    .iter()
                    .any(|&(start, end)| (start..end).contains(&relative))
        } else {
            false
        }
    }

    pub(super) fn operation_line(&self, line: usize) -> bool {
        line.checked_sub(self.tail)
            .is_some_and(|relative| operation_rows.contains(&relative))
    }
}

pub(super) fn scan(text: &str) -> Result<catalogue<'_>, error> {
    let mut rows = input::new(text)?;
    let mut result = catalogue::new();
    result.spans[0] = rows.verify(&constants_unit)?;
    // Keep the application literal declarations between the two
    // authenticated constant groups in the ordinary parser.
    rows.find_unit(stock_header)?;
    let (expected, bool_result) = if rows
        .remaining
        .lines()
        .nth(104)
        .and_then(|line| line.strip_prefix("enum "))
        == Some(crate::choice_records::bool_result_schema)
    {
        (&stock_bool_first, 104)
    } else {
        (&stock, 114)
    };
    result.spans[1] = rows.verify(expected)?;
    rows.find_after_function(suffix_header)?;
    result.spans[2] = rows.verify(&suffix)?;
    result.file_time = Some(layout {
        stock: result.spans[1].0,
        bool_result,
        tail: result.spans[2].0,
    });
    Ok(result)
}
