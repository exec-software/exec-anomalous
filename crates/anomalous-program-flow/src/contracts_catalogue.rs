//! Byte-bound inert core catalogue for the bundled contracts profile.
//!
//! Each pin covers complete SDK rows, including annotation and source-line
//! metadata. Application declarations stay in the ordinary validator.

use super::{error, record_identifier, trim};
use anomalous_program_manifest::sha256;

mod entropy;
mod file_time;

const preamble: &str = "# NIL Textual Module\nmodule root\n\n# String constants\n";
const sort_header: &str =
    "# declaration_line 24\nfunction nil__std__core__merge_sort_indices__i32(";
const range_header: &str = "# declaration_line 11\nfunction nil__std__collections__range(";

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

// Guide constructs shares S1 with the application. The remaining core
// constants have the same checked bytes as the corresponding contracts rows.
const nonempty_core_constants_unit: unit = unit {
    bytes: 1_188,
    lines: 32,
    digest: [
        0x8d, 0x6a, 0xb2, 0x94, 0xfc, 0x96, 0x1f, 0x58, 0x41, 0x88, 0xd1, 0x47, 0x09, 0x75, 0x16,
        0x66, 0x82, 0x2d, 0x3d, 0xe8, 0x35, 0xaa, 0xc7, 0xe4, 0x61, 0xa8, 0x48, 0xc9, 0xe3, 0x8f,
        0x5c, 0xa1,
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

// The byte-access edition adds the stock text catalogue and its dormant
// string-vector specializations. Its collections declarations straddle main.
const byte_constants_unit: unit = unit {
    bytes: 276,
    lines: 15,
    digest: [
        0xf2, 0x37, 0x03, 0x03, 0xa8, 0xef, 0xaf, 0x96, 0x96, 0x7d, 0xae, 0x93, 0x8d, 0x85, 0x5d,
        0xa9, 0xbe, 0x69, 0xa7, 0x5d, 0xd6, 0xdd, 0xea, 0xa3, 0x2b, 0x89, 0xb4, 0x9a, 0x34, 0x2b,
        0x6e, 0x0c,
    ],
};

const byte_records_unit: unit = unit {
    bytes: 880,
    lines: 46,
    digest: [
        0xd0, 0x64, 0x97, 0xc7, 0xc4, 0x14, 0x87, 0x15, 0x57, 0xd7, 0xf2, 0x3c, 0x0b, 0xa7, 0x9d,
        0x1b, 0x2a, 0x03, 0xa3, 0xc0, 0xcd, 0x75, 0x0e, 0xfd, 0xe0, 0x33, 0x28, 0x70, 0xa1, 0xfb,
        0xa1, 0x64,
    ],
};

const byte_enums_unit: unit = unit {
    bytes: 842,
    lines: 57,
    digest: [
        0xd4, 0xf0, 0x99, 0xc3, 0x97, 0x44, 0x97, 0x13, 0xd1, 0x28, 0x2d, 0x9c, 0xa1, 0x1a, 0xb6,
        0x6e, 0x0b, 0x21, 0x9a, 0x56, 0xa0, 0x5d, 0x01, 0xcd, 0x71, 0x28, 0x47, 0x0a, 0x4b, 0x3c,
        0x13, 0x1b,
    ],
};

const first_byte_collections_unit: unit = unit {
    bytes: 3063,
    lines: 94,
    digest: [
        0xb9, 0x87, 0x94, 0x4c, 0xd3, 0x5b, 0x1a, 0xb4, 0xee, 0xf7, 0xc9, 0xbd, 0x5b, 0x19, 0x2e,
        0x53, 0x28, 0xa0, 0x7a, 0xcc, 0xa8, 0x11, 0x93, 0x5d, 0x68, 0xc7, 0x13, 0xc9, 0xef, 0xab,
        0x72, 0xf7,
    ],
};

const last_byte_collections_unit: unit = unit {
    bytes: 2070,
    lines: 56,
    digest: [
        0xa1, 0x59, 0x8f, 0x58, 0xd6, 0xe2, 0x1b, 0x3c, 0xa9, 0xaf, 0x1d, 0x6d, 0xca, 0x6a, 0x6b,
        0x3e, 0x36, 0x93, 0xde, 0x01, 0x76, 0xb4, 0xb5, 0x90, 0xca, 0x10, 0x19, 0xfe, 0x62, 0xd8,
        0xc0, 0xcb,
    ],
};

const byte_text_functions_unit: unit = unit {
    bytes: 123895,
    lines: 3078,
    digest: [
        0x84, 0xf1, 0x50, 0x9f, 0xd4, 0xe8, 0xe4, 0x4a, 0x00, 0x15, 0x0f, 0x96, 0x54, 0x1e, 0x3f,
        0x50, 0x8c, 0xcb, 0xb4, 0x04, 0xc4, 0xb4, 0x92, 0xd1, 0x3d, 0xd1, 0x07, 0xf6, 0x28, 0xab,
        0x92, 0xe7,
    ],
};

const byte_vec_functions_unit: unit = unit {
    bytes: 4895,
    lines: 121,
    digest: [
        0x43, 0x04, 0xe8, 0xcd, 0x30, 0x74, 0x6a, 0xfc, 0xae, 0x13, 0x44, 0x1b, 0x5f, 0x13, 0x28,
        0x94, 0xd5, 0x92, 0xbc, 0x91, 0x26, 0x16, 0xc4, 0x64, 0x99, 0xcd, 0x39, 0xfa, 0x13, 0x87,
        0x40, 0x02,
    ],
};

const byte_wrapper_symbols: &[&str] = &[
    "nil__std__core___convert_i32_to_char",
    "nil__std__core__Convert__i32_to_char",
    "nil__std__text__length",
    "nil__std__text__byte_at",
    "nil__std__text__from_byte",
];

const byte_vector_symbols: &[&str] = &[
    "nil::std::collections::vec",
    "vec__new__text",
    "vec__push__String",
    "vec__length__String",
    "Option__unwrap__String",
    "vec__get__String",
    "vec__push__String__L_if_else_1",
    "vec__push__String__L_if_end_0",
    "Option__unwrap__String__L_match_case_1",
    "Option__unwrap__String__L_match_end_0",
    "vec__get__String__L_or_true_2",
    "vec__get__String__L_or_end_3",
    "vec__get__String__L_if_end_0",
];

struct byte_wrappers {
    lines: [(usize, usize); 5],
    operations: [usize; 4],
}

impl byte_wrappers {
    fn new(core: usize, text: usize) -> Self {
        // These offsets are relative to SHA-verified function groups. Keep
        // complete declarations, while the three inert annotation rows remain
        // outside the live ranges.
        Self {
            lines: [
                (core + 1_244, core + 1_254), // Internal scalar converter.
                (core + 1_574, core + 1_585), // Public Convert shim.
                (text + 2_802, text + 2_811), // length
                (text + 3_053, text + 3_065), // byte_at
                (text + 3_067, text + 3_077), // from_byte
            ],
            operations: [core + 1_251, text + 2_806, text + 3_062, text + 3_074],
        }
    }
}

// The extensions catalogue has two static function groups surrounding the
// ordinary application functions. The core, collections, pattern and text
// definitions are all covered, including uncalled definitions and annotations.
const extension_constants_unit: unit = unit {
    bytes: 1918,
    lines: 55,
    digest: [
        0x7c, 0x6b, 0xbb, 0xb3, 0x49, 0x59, 0xb8, 0x9d, 0x8b, 0x5b, 0x27, 0x51, 0x18, 0x0f, 0xa0,
        0x8f, 0xa2, 0x88, 0x48, 0xdd, 0x18, 0x1f, 0xbd, 0x84, 0x8b, 0x76, 0x7f, 0x5f, 0xcc, 0x0c,
        0x4d, 0xf0,
    ],
};

const extension_tail_constants_unit: unit = unit {
    bytes: 137,
    lines: 3,
    digest: [
        0xf6, 0x3c, 0x91, 0x7e, 0xcf, 0x4d, 0x5e, 0x4b, 0x3f, 0xd0, 0x17, 0x92, 0xe9, 0x1d, 0x0f,
        0xcd, 0x3b, 0xb5, 0x35, 0x35, 0xef, 0xf6, 0x98, 0xc0, 0x7f, 0x9b, 0x0d, 0x21, 0x8e, 0x99,
        0x04, 0x6d,
    ],
};

const extension_records_unit: unit = unit {
    bytes: 947,
    lines: 51,
    digest: [
        0x4f, 0x66, 0xcb, 0x78, 0x5c, 0x43, 0xd1, 0x2c, 0x82, 0xf7, 0x9b, 0x0c, 0xc4, 0x26, 0x32,
        0xd3, 0x9a, 0x07, 0x86, 0x75, 0x85, 0x36, 0xe0, 0xea, 0x6c, 0xbb, 0x23, 0xc3, 0x04, 0x58,
        0x95, 0x8d,
    ],
};

const extension_vector_unit: unit = unit {
    bytes: 103,
    lines: 5,
    digest: [
        0x52, 0x98, 0xac, 0x2e, 0xd1, 0x54, 0xbf, 0xa0, 0x54, 0x0d, 0xff, 0xd1, 0xc6, 0x45, 0x32,
        0x74, 0xd8, 0x7f, 0xac, 0x07, 0xb7, 0xc9, 0xfe, 0x5d, 0x55, 0x9b, 0x55, 0xa3, 0x77, 0x64,
        0x51, 0x9c,
    ],
};

const extension_enums_unit: unit = unit {
    bytes: 1268,
    lines: 72,
    digest: [
        0x97, 0xe2, 0xa8, 0x3e, 0xe9, 0x21, 0x1f, 0x32, 0xfa, 0x11, 0x0e, 0x34, 0xba, 0x44, 0xa4,
        0x59, 0x11, 0xad, 0x55, 0x17, 0x2b, 0xd8, 0x84, 0x8c, 0x87, 0x6d, 0xa3, 0x89, 0x09, 0xe6,
        0xb4, 0xfc,
    ],
};

const extension_functions_unit: unit = unit {
    bytes: 342069,
    lines: 8579,
    digest: [
        0x13, 0x8e, 0x6f, 0x84, 0x46, 0xb8, 0x5d, 0x16, 0x28, 0x96, 0x34, 0x58, 0x77, 0x88, 0xf2,
        0xc5, 0x43, 0xbf, 0xc6, 0x03, 0xeb, 0xa3, 0xe4, 0x3e, 0x6f, 0x56, 0x50, 0x3f, 0x90, 0xcf,
        0xdc, 0x82,
    ],
};

const extension_tail_functions_unit: unit = unit {
    bytes: 64329,
    lines: 1422,
    digest: [
        0xd8, 0x58, 0x6c, 0xae, 0x42, 0x49, 0x56, 0xd1, 0x65, 0x7d, 0xd6, 0x7b, 0xaa, 0x54, 0x6e,
        0x7f, 0x6d, 0x07, 0xfe, 0x9a, 0x15, 0xf1, 0x84, 0x6a, 0x27, 0xb6, 0x2c, 0x4d, 0x38, 0xc4,
        0xee, 0x9b,
    ],
};

const extension_pattern_alias_suffix: &str = "::Option_nil__std__text__PatternMatch_";

// Unqualified specializations from the verified Result/Option tail.
const extension_choice_symbols: &[&str] = &[
    "Result__is_error__nil__std__core__Option_nil__std__text__PatternMatch___String",
    "Result__unwrap_error__nil__std__core__Option_nil__std__text__PatternMatch___String",
    "Result__unwrap__nil__std__core__Option_nil__std__text__PatternMatch___String",
    "Option__is_none__nil__std__text__PatternMatch",
    "Option__unwrap__nil__std__text__PatternMatch",
    "Option__unwrap__i64",
    "Result__is_error__array_i64___String",
    "Result__unwrap_error__array_i64___String",
    "Result__unwrap__array_i64___String",
];

pub(super) struct catalogue<'a> {
    spans: [(usize, usize); 7],
    live_options: [Option<&'a str>; 2],
    byte: Option<byte_wrappers>,
    extensions_alias: Option<&'a str>,
    shared_empty_constant: bool,
    entropy: Option<entropy::layout>,
    file_time: Option<file_time::layout>,
}

impl<'a> catalogue<'a> {
    pub(super) const fn new() -> Self {
        Self {
            spans: [(0, 0); 7],
            live_options: [None; 2],
            byte: None,
            extensions_alias: None,
            shared_empty_constant: false,
            entropy: None,
            file_time: None,
        }
    }

    pub(super) fn scan(text: &'a str) -> Result<Self, error> {
        Self::scan_edition(text, false)
    }

    pub(super) fn scan_map(text: &'a str) -> Result<Self, error> {
        Self::scan_edition(text, true)
    }

    pub(super) fn scan_entropy(text: &'a str) -> Result<Self, error> {
        entropy::scan(text)
    }

    pub(super) fn entropy_operation_line(&self, index: usize) -> bool {
        self.entropy
            .as_ref()
            .is_some_and(|entropy| entropy.operation_line(index))
    }

    pub(super) fn scan_file_time(text: &'a str) -> Result<Self, error> {
        file_time::scan(text)
    }

    pub(super) fn file_time_operation_line(&self, index: usize) -> bool {
        self.file_time
            .as_ref()
            .is_some_and(|file_time| file_time.operation_line(index))
    }

    pub(super) fn scan_byte_access(text: &'a str) -> Result<Self, error> {
        let mut result = Self::new();
        let mut rows = input::new(text)?;
        result.spans[0] = rows.verify(&constants_unit)?;
        // S34 is shared by the verified text catalogue and main. Keep the
        // exact row accessible to the normal constant table.
        if rows.next_line()? != "const S34 = \"A\"" {
            return Err(error::unsupported);
        }
        result.spans[1] = rows.verify(&byte_constants_unit)?;
        rows.find_marker("# Struct definitions")?;
        result.spans[2] = rows.verify(&byte_records_unit)?;
        rows.find_marker("# Enum definitions")?;
        result.spans[3] = rows.verify(&byte_enums_unit)?;
        let (core, _) = rows.verify(&functions_unit)?;
        let (_, first_collections_end) = rows.verify(&first_byte_collections_unit)?;
        result.spans[4] = (core, first_collections_end);
        rows.find_after_function(range_header)?;
        let (ranges, _) = rows.verify(&last_byte_collections_unit)?;
        let (text, _) = rows.verify(&byte_text_functions_unit)?;
        rows.verify(&sort_helpers_unit)?;
        let (_, vectors_end) = rows.verify(&byte_vec_functions_unit)?;
        result.spans[5] = (ranges, vectors_end);
        result.byte = Some(byte_wrappers::new(core, text));
        Ok(result)
    }

    pub(super) fn byte_operation_line(&self, index: usize) -> bool {
        self.byte
            .as_ref()
            .is_some_and(|byte| byte.operations.contains(&index))
    }

    pub(super) fn scan_extensions(text: &'a str) -> Result<Self, error> {
        let mut result = Self::new();
        let mut rows = input::new(text)?;
        // The app's repetition helper shares the stock empty string.
        rows.live_empty_constant()?;
        result.shared_empty_constant = true;
        result.spans[0] = rows.verify(&extension_constants_unit)?;
        rows.find_unit("const S62 = ")?;
        result.spans[1] = rows.verify(&extension_tail_constants_unit)?;
        rows.find_marker("# Struct definitions")?;
        result.spans[2] = rows.verify(&extension_records_unit)?;
        rows.find_unit("struct nil::std::collections::vec<text>\n")?;
        result.spans[3] = rows.verify(&extension_vector_unit)?;
        rows.find_marker("# Enum definitions")?;
        let (enums, _) = rows.verify(&extension_enums_unit)?;
        result.extensions_alias = Some(rows.extension_pattern_aliases()?);
        let (_, enums_end) = rows.verify(&last_enums_unit)?;
        result.spans[4] = (enums, enums_end);
        result.spans[5] = rows.verify(&extension_functions_unit)?;
        rows.find_after_function(sort_header)?;
        result.spans[6] = rows.verify(&extension_tail_functions_unit)?;
        Ok(result)
    }

    pub(super) fn scan_guide_constructs(text: &'a str) -> Result<Self, error> {
        let mut result = Self::new();
        let mut rows = input::new(text)?;
        // The application fault handler compares its reason to the stock empty
        // string. Other app constants stay in the ordinary constant table.
        rows.live_empty_constant()?;
        result.shared_empty_constant = true;
        result.spans[0] = rows.verify(&nonempty_core_constants_unit)?;
        rows.find_marker("# Struct definitions")?;
        result.spans[1] = rows.verify(&records_unit)?;
        rows.find_marker("# Enum definitions")?;
        result.spans[2] = rows.verify(&first_enums_unit)?;
        // Only the guide's ordinary job-state declaration occupies this gap.
        // Keep its entire declaration visible to the ordinary enum parser.
        let book = rows
            .next_line()?
            .strip_prefix("enum ")
            .and_then(|name| name.strip_suffix("::job_state"))
            .ok_or(error::unsupported)?;
        record_identifier(book)?;
        rows.find_marker("end enum")?;
        if !rows.next_line()?.is_empty() {
            return Err(error::unsupported);
        }
        result.spans[3] = rows.verify(&last_enums_unit)?;
        result.spans[4] = rows.verify(&functions_unit)?;
        rows.find_after_function(sort_header)?;
        result.spans[6] = rows.verify(&sort_helpers_unit)?;
        Ok(result)
    }

    fn scan_edition(text: &'a str, with_map: bool) -> Result<Self, error> {
        let mut result = Self::new();
        let mut rows = input::new(text)?;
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
        rows.find_after_function(sort_header)?;
        result.spans[6] = rows.verify(&sort_helpers_unit)?;
        Ok(result)
    }

    pub(super) fn skip_line(&self, line: usize) -> bool {
        self.spans
            .iter()
            .any(|&(start, end)| (start..end).contains(&line))
            && !self.byte.as_ref().is_some_and(|byte| {
                byte.lines
                    .iter()
                    .any(|&(start, end)| (start..end).contains(&line))
            })
            && !self
                .entropy
                .as_ref()
                .is_some_and(|entropy| entropy.keep_line(line))
            && !self
                .file_time
                .as_ref()
                .is_some_and(|file_time| file_time.keep_line(line))
    }

    pub(super) fn denies_symbol(&self, mut text: &str) -> bool {
        if self.spans[0].1 == 0 {
            return false;
        }
        let separator =
            |ch: char| !ch.is_ascii_alphanumeric() && !matches!(ch, '_' | ':' | '.' | '$');
        let byte_catalogue = self.byte.is_some();
        let extensions = self.extensions_alias.is_some();
        let entropy_catalogue = self.entropy.is_some();
        let file_time_catalogue = self.file_time.is_some();
        let text_catalogue = byte_catalogue || extensions || entropy_catalogue;
        let catalogue_results = if entropy_catalogue {
            entropy::result_names
        } else if file_time_catalogue {
            file_time::result_names
        } else {
            &[]
        };
        let core_constants_start = if self.shared_empty_constant || entropy_catalogue {
            2
        } else {
            1
        };
        loop {
            text = text.trim_start_matches(separator);
            if text.is_empty() {
                return false;
            }
            let mut live_choices = self
                .live_options
                .iter()
                .flatten()
                .copied()
                .chain(catalogue_results.iter().copied());
            if let Some(rest) = live_choices.find_map(|choice| {
                text.strip_prefix(choice).filter(|rest| {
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
            if (byte_catalogue && byte_wrapper_symbols.contains(&part))
                || (entropy_catalogue && entropy::wrapper_symbols.contains(&part))
                || (file_time_catalogue && file_time::wrapper_symbols.contains(&part))
            {
                text = rest;
                continue;
            }
            if part.starts_with("nil__std__core__")
                || part.starts_with("nil::std::core::")
                || part == "i32__to_text"
                || ((self.live_options[0].is_some() || text_catalogue)
                    && collections_symbols.contains(&part))
                || (text_catalogue
                    && (part.starts_with("nil__std__text__")
                        || part.starts_with("nil::std::text::")
                        || byte_vector_symbols.contains(&part)))
                || (entropy_catalogue
                    && (part.starts_with("nil__std__security__")
                        || part.starts_with("nil::std::security::")))
                || (file_time_catalogue
                    && (part.starts_with("nil__std__io__") || part.starts_with("nil::std::io::")))
                || (extensions
                    && (self.extensions_alias.is_some_and(|alias| {
                        part.strip_prefix(alias)
                            .is_some_and(|suffix| suffix.is_empty() || suffix.starts_with("::"))
                    }) || extension_choice_symbols.iter().any(|name| {
                        part == *name
                            || part
                                .strip_prefix(*name)
                                .is_some_and(|suffix| suffix.starts_with("__L_"))
                    })))
                || part.strip_prefix('S').is_some_and(|number| {
                    !number.starts_with('0')
                        && number.bytes().all(|byte| byte.is_ascii_digit())
                        && number.parse::<u8>().is_ok_and(|number| {
                            (core_constants_start..=33).contains(&number)
                                || (extensions
                                    && ((34..=56).contains(&number) || (62..=64).contains(&number)))
                                || (byte_catalogue && (35..=49).contains(&number))
                                || (entropy_catalogue && (35..=50).contains(&number))
                                || (file_time_catalogue && (37..=52).contains(&number))
                        })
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
    fn new(text: &'a str) -> Result<Self, error> {
        Ok(Self {
            remaining: text.strip_prefix(preamble).ok_or(error::unsupported)?,
            line: 4,
        })
    }

    fn next_line(&mut self) -> Result<&'a str, error> {
        let (line, remaining) = self.remaining.split_once('\n').ok_or(error::unsupported)?;
        self.remaining = remaining;
        self.line += 1;
        Ok(line)
    }

    fn live_empty_constant(&mut self) -> Result<(), error> {
        if self.next_line()? != "const S1 = \"\"" {
            return Err(error::unsupported);
        }
        Ok(())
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

    fn find_unit(&mut self, first_row: &str) -> Result<(), error> {
        while !self.remaining.starts_with(first_row) {
            self.next_line()?;
        }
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

    fn extension_pattern_aliases(&mut self) -> Result<&'a str, error> {
        let (name, payload) = self.option()?;
        let book = name
            .strip_suffix(extension_pattern_alias_suffix)
            .ok_or(error::unsupported)?;
        record_identifier(book)?;
        if payload != "nil::std::text::PatternMatch" {
            return Err(error::unsupported);
        }
        // The compiler emits this same descriptive alias seven times.
        for _ in 1..7 {
            if self.option()? != (name, payload) {
                return Err(error::unsupported);
            }
        }
        Ok(name)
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

    fn find_after_function(&mut self, header: &str) -> Result<(), error> {
        let mut in_function = false;
        let mut after_function = false;
        loop {
            if after_function && self.remaining.starts_with(header) {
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
