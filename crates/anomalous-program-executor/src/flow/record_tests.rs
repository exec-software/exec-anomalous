extern crate std;

use super::*;
use crate::{console_request, service_error};
use anomalous_program_flow::{record, sha256, validation_workspace};
use anomalous_program_manifest::maximum_image_bytes;
use std::{boxed::Box, format, string::String, vec, vec::Vec};

#[derive(Default)]
struct recorder {
    output: Vec<u8>,
    identities: Vec<[u8; 32]>,
    refuse: bool,
}
impl console_sink for recorder {
    fn write(&mut self, request: console_request<'_>) -> Result<(), service_error> {
        assert_eq!(request.sequence(), self.identities.len() + 1);
        self.identities.push(request.edition_identity());
        if self.refuse {
            return Err(service_error::refused);
        }
        self.output.extend_from_slice(request.bytes());
        Ok(())
    }
}
fn source(body: &str, helpers: &str) -> String {
    source_with_layouts(
        body,
        helpers,
        "struct sample::point\n    x: i64\n    y: i64\nend struct",
    )
}
fn source_with_layouts(body: &str, helpers: &str, layouts: &str) -> String {
    format!(
        "# NIL Textual Module\nmodule record_test\n# String constants\nconst S0 = \"hello \"\nconst S1 = \"world\"\n# Struct definitions\n{layouts}\n@ai_context(\"Exercise bounded shared records\")\n# declaration_line 1\nfunction main -> i64:\n{body}\nend function\n{helpers}"
    )
}
fn helper(name: &str, parameters: &str, result: &str, body: &str) -> String {
    format!(
        "# declaration_line 1\nfunction {name}{parameters} -> {result}:\n{body}\nend function\n"
    )
}
fn with_storage(test: impl FnOnce() + Send) {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn_scoped(scope, test)
            .unwrap()
            .join()
            .unwrap();
    });
}
fn assert_cleared(workspace: &execution_workspace<'_>) {
    assert!(workspace.arrays.is_clear());
    assert!(workspace.records.is_clear());
    assert_eq!(
        (
            workspace.depth,
            workspace.frame_count,
            workspace.pc,
            workspace.line
        ),
        (0, 0, 0, 0)
    );
    assert_eq!(workspace.stats, statistics::default());
    assert_eq!(workspace.text.used, 0);
    assert!(workspace.text.storage.iter().all(|byte| *byte == 0));
    assert!(
        workspace
            .values
            .iter()
            .all(|item| matches!(item, value::integer(0)))
    );
    assert!(
        workspace
            .frames
            .iter()
            .all(|frame| frame.locals.iter().all(Option::is_none))
    );
}

const surface_layout: &str = "struct tour::surface\n label: String\n count: i64\nend struct\nclass tour::surface 0\nend class";

#[test]
fn cross_book_text_fields_share_record_aliases_without_replacing_existing_text_values() {
    with_storage(|| {
        let edition = source_with_layouts(
            "NEW_STRUCT tour::surface\nSTORE_LOCAL original\nLOAD_LOCAL original\nSTORE_LOCAL alias\n\
             LOAD_LOCAL alias\nPUSH_CONST_STR S0\nSET_FIELD label\nPOP\n\
             LOAD_LOCAL original\nGET_FIELD label\nSTORE_LOCAL literal\n\
             LOAD_LOCAL alias\nLOAD_LOCAL literal\nPUSH_CONST_STR S1\nSTR_CONCAT\nSET_FIELD label\nPOP\n\
             LOAD_LOCAL original\nGET_FIELD label\nSTORE_LOCAL computed\n\
             LOAD_LOCAL original\nPUSH_CONST_STR S1\nSET_FIELD label\nPOP\n\
             LOAD_LOCAL literal\nCALL console__write 1\nLOAD_LOCAL computed\nCALL println 1\n\
             LOAD_LOCAL alias\nGET_FIELD label\nCALL println 1\n\
             PUSH_CONST 0\nCAST bool\nCALL console__write 1\nPUSH_CONST 1\nCAST bool\nCALL println 1\n\
             LOAD_LOCAL alias\nGET_FIELD count\nRET",
            "",
            surface_layout,
        );
        let mut validation = Box::new(validation_workspace::new());
        let mut image = vec![0; maximum_image_bytes];
        let size = anomalous_program_flow::cross_book::encode(
            edition.as_bytes(),
            &mut image,
            &mut validation,
        )
        .unwrap();
        let admitted =
            anomalous_program_flow::cross_book::admit(&image[..size], 1, &mut validation).unwrap();
        assert_eq!(admitted.profile(), 16);
        let mut workspace = Box::new(execution_workspace::new());
        let mut sink = recorder::default();
        let result = execute(&admitted, limits::default(), &mut workspace, &mut sink);
        assert_eq!(result.outcome, Ok(0));
        assert_eq!(sink.output, b"hello hello world\nworld\n01\n");
        assert_eq!(result.statistics.console_calls, 5);
        assert_eq!(result.statistics.output_bytes, sink.output.len());
        assert!(
            sink.identities
                .iter()
                .all(|identity| *identity == sha256(edition.as_bytes()))
        );
        assert_cleared(&workspace);
    });
}

#[test]
fn cross_book_unset_text_faults_and_wrong_field_types_cannot_mutate_cells() {
    with_storage(|| {
        let edition = source_with_layouts(
            "PUSH_CONST_STR S1\nCALL println 1\nNEW_STRUCT tour::surface\nGET_FIELD label\nCALL println 1\nPUSH_CONST 0\nRET",
            "",
            surface_layout,
        );
        let mut validation = Box::new(validation_workspace::new());
        let mut image = vec![0; maximum_image_bytes];
        let size = anomalous_program_flow::cross_book::encode(
            edition.as_bytes(),
            &mut image,
            &mut validation,
        )
        .unwrap();
        let admitted =
            anomalous_program_flow::cross_book::admit(&image[..size], 1, &mut validation).unwrap();
        let program = admitted.program();
        let layout = &program.record_layouts()[0];
        let [label, count] = layout.field_ids() else {
            panic!("text and integer fields expected")
        };
        let mut workspace = Box::new(execution_workspace::new());
        let record = workspace.records.allocate(program, 0).unwrap();
        assert_eq!(
            workspace
                .records
                .set(program, record, *label, value::integer(7)),
            Err(error::invalid_state)
        );
        assert!(matches!(
            workspace.records.get(program, record, *label),
            Err(error::record_uninitialized)
        ));
        workspace
            .records
            .set(program, record, *label, value::text("retained"))
            .unwrap();
        assert_eq!(
            workspace
                .records
                .set(program, record, *label, value::boolean(true)),
            Err(error::invalid_state)
        );
        assert_eq!(
            workspace
                .records
                .set(program, record, *count, value::text("invalid")),
            Err(error::invalid_state)
        );
        assert!(matches!(
            workspace.records.get(program, record, *label),
            Ok(value::text("retained"))
        ));
        assert!(matches!(
            workspace.records.get(program, record, *count),
            Ok(value::integer(0))
        ));

        let mut sink = recorder::default();
        let result = execute(&admitted, limits::default(), &mut workspace, &mut sink);
        assert_eq!(result.outcome, Err(error::record_uninitialized));
        assert_eq!(result.statistics.console_calls, 1);
        assert_eq!(sink.output, b"world\n");
        assert_cleared(&workspace);
    });
}

fn dispatch_source(body: &str) -> String {
    let layouts = "struct sample::base\n    x: i64\nend struct\n\
                   struct sample::derived\n    bonus: i64\n    x: i64\nend struct\n\
                   struct sample::holder\n    saved: sample::base\nend struct\n\
                   class sample::base 0\n    method sample sample::base::sample \"sample::base\" \"i64\" 1 0 1 \"i64\"\nend class\n\
                   class sample::derived 0\n    base sample::base\n    method sample sample::derived::sample \"sample::derived\" \"i64\" 1 0 1 \"i64\"\nend class";
    let mut methods = helper(
        "sample::base::sample",
        "(self: sample::base, raw: i64)",
        "i64",
        "STORE_LOCAL raw\nSTORE_LOCAL self\nLOAD_LOCAL raw\nLOAD_LOCAL self\nGET_FIELD x\nADD i64\nRET",
    );
    methods.push_str(&helper(
        "sample::derived::sample",
        "(self: sample::derived, raw: i64)",
        "i64",
        "STORE_LOCAL raw\nSTORE_LOCAL self\nLOAD_LOCAL self\nLOAD_LOCAL raw\nSET_FIELD x\nPOP\n\
         LOAD_LOCAL raw\nLOAD_LOCAL self\nGET_FIELD bonus\nADD i64\nRET",
    ));
    source_with_layouts(body, &methods, layouts)
}

#[test]
fn ancestor_view_dispatches_to_the_override_and_keeps_shared_fields() {
    with_storage(|| {
        let edition = dispatch_source(
            "NEW_STRUCT sample::derived\nPUSH_CONST 7\nSET_FIELD bonus\nSTORE_LOCAL full\n\
             LOAD_LOCAL full\nCLASS_UPCAST sample::base\nSTORE_LOCAL base_view\n\
             LOAD_LOCAL base_view\nPUSH_CONST 3\nSET_FIELD x\nPOP\n\
             NEW_STRUCT sample::holder\nLOAD_LOCAL base_view\nSET_FIELD saved\nSTORE_LOCAL holder\n\
             PUSH_CONST 100\nLOAD_LOCAL holder\nGET_FIELD saved\nPUSH_CONST 5\n\
             CALL_METHOD sample::base sample 2\nADD i64\nCALL println 1\n\
             LOAD_LOCAL full\nGET_FIELD bonus\nCALL println 1\n\
             LOAD_LOCAL full\nGET_FIELD x\nCALL println 1\n\
             NEW_STRUCT sample::base\nPUSH_CONST 5\nCALL_METHOD sample::base sample 2\nCALL println 1\nPUSH_CONST 0\nRET",
        );
        let mut validation = Box::new(validation_workspace::new());
        let mut image = vec![0; maximum_image_bytes];
        let size = anomalous_program_flow::cross_language::encode(
            edition.as_bytes(),
            &mut image,
            &mut validation,
        )
        .unwrap();
        let admitted =
            anomalous_program_flow::cross_language::admit(&image[..size], 1, &mut validation)
                .unwrap();
        assert_eq!(admitted.profile(), 17);
        let program = admitted.program();
        let mut workspace = Box::new(execution_workspace::new());

        let derived = workspace.records.allocate(program, 1).unwrap();
        let bonus = program.record_layouts()[1].field_ids()[0];
        let base = workspace.records.upcast(program, derived, 0).unwrap();
        assert!(matches!(
            workspace.records.upcast(program, base, 1),
            Err(error::invalid_state)
        ));
        assert!(matches!(
            workspace.records.get(program, base, bonus),
            Err(error::invalid_state)
        ));
        assert!(matches!(
            workspace.records.get(program, derived, bonus),
            Ok(value::integer(0))
        ));

        let mut sink = recorder::default();
        let result = execute(&admitted, limits::default(), &mut workspace, &mut sink);
        assert_eq!(result.outcome, Ok(0));
        assert_eq!(sink.output, b"112\n7\n5\n5\n");
        assert_eq!(result.statistics.console_calls, 4);
        assert!(
            sink.identities
                .iter()
                .all(|identity| *identity == sha256(edition.as_bytes()))
        );
        assert_cleared(&workspace);
    });
}

#[test]
fn virtual_calls_use_the_normal_frame_and_instruction_limits() {
    with_storage(|| {
        let edition = dispatch_source(
            "PUSH_CONST_STR S0\nCALL console__write 1\n\
             NEW_STRUCT sample::derived\nCLASS_UPCAST sample::base\nPUSH_CONST 5\n\
             CALL_METHOD sample::base sample 2\nRET",
        );
        let mut validation = Box::new(validation_workspace::new());
        let mut image = vec![0; maximum_image_bytes];
        let size = anomalous_program_flow::cross_language::encode(
            edition.as_bytes(),
            &mut image,
            &mut validation,
        )
        .unwrap();
        let admitted =
            anomalous_program_flow::cross_language::admit(&image[..size], 1, &mut validation)
                .unwrap();
        let mut workspace = Box::new(execution_workspace::new());
        for (budget, refusal, instructions) in [
            (
                limits {
                    frames: 1,
                    ..limits::default()
                },
                error::frame_limit,
                6,
            ),
            (
                limits {
                    instructions: 5,
                    ..limits::default()
                },
                error::instruction_limit,
                5,
            ),
        ] {
            let mut sink = recorder::default();
            let result = execute(&admitted, budget, &mut workspace, &mut sink);
            assert_eq!(result.outcome, Err(refusal));
            assert_eq!(result.statistics.instructions, instructions);
            assert_eq!(result.statistics.console_calls, 1);
            assert_eq!(sink.output, b"hello ");
            assert_cleared(&workspace);
        }
        let mut sink = recorder::default();
        let result = execute(
            &admitted,
            limits {
                frames: 2,
                ..limits::default()
            },
            &mut workspace,
            &mut sink,
        );
        assert_eq!(result.outcome, Ok(5));
        assert_eq!(sink.output, b"hello ");
        assert_cleared(&workspace);
    });
}

#[test]
fn inherited_relay_dispatches_through_the_abstract_view_of_the_same_object() {
    with_storage(|| {
        let layouts = r#"struct sample::reader
    level: i64
end struct
struct sample::constant_reader
    level: i64
end struct
struct sample::offset_reader
    bonus: i64
    level: i64
end struct
class sample::reader 1
    method read_level - "sample::reader" "i64" 1 1 0
    method relay sample::reader::relay "sample::reader" "i64" 0 0 0
end class
class sample::constant_reader 0
    base sample::reader
    method read_level sample::constant_reader::read_level "sample::constant_reader" "i64" 1 0 0
end class
class sample::offset_reader 0
    base sample::constant_reader
    method read_level sample::offset_reader::read_level "sample::offset_reader" "i64" 1 0 0
    method relay sample::offset_reader::relay "sample::offset_reader" "i64" 0 0 0
end class"#;
        let mut methods = helper(
            "sample::reader::relay",
            "(self: sample::reader)",
            "i64",
            "STORE_LOCAL self\nLOAD_LOCAL self\nCALL_METHOD sample::reader read_level 1\nRET",
        );
        methods.push_str(&helper(
            "sample::constant_reader::read_level",
            "(self: sample::constant_reader)",
            "i64",
            "STORE_LOCAL self\nLOAD_LOCAL self\nGET_FIELD level\nRET",
        ));
        methods.push_str(&helper(
            "sample::offset_reader::read_level",
            "(self: sample::offset_reader)",
            "i64",
            "STORE_LOCAL self\nLOAD_LOCAL self\nLOAD_LOCAL self\nGET_FIELD level\n\
             LOAD_LOCAL self\nGET_FIELD bonus\nADD i64\nSET_FIELD level\nGET_FIELD level\nRET",
        ));
        methods.push_str(&helper(
            "sample::offset_reader::relay",
            "(self: sample::offset_reader)",
            "i64",
            "STORE_LOCAL self\nPUSH_CONST 99\nRET",
        ));
        let edition = source_with_layouts(
            "PUSH_CONST_STR S0\nCALL console__write 1\nNEW_STRUCT sample::offset_reader\n\
             PUSH_CONST 5\nSET_FIELD level\nPUSH_CONST 7\nSET_FIELD bonus\nSTORE_LOCAL full\n\
             LOAD_LOCAL full\nCLASS_UPCAST sample::reader\nSTORE_LOCAL viewed\n\
             LOAD_LOCAL full\nCLASS_UPCAST sample::constant_reader\n\
             CALL_METHOD sample::constant_reader relay 1\nCALL println 1\n\
             LOAD_LOCAL viewed\nGET_FIELD level\nCALL println 1\n\
             LOAD_LOCAL full\nCALL_METHOD sample::offset_reader relay 1\nCALL println 1\n\
             LOAD_LOCAL full\nGET_FIELD bonus\nRET",
            &methods,
            layouts,
        );
        let mut validation = Box::new(validation_workspace::new());
        let mut image = vec![0; maximum_image_bytes];
        let size = anomalous_program_flow::class_twins::encode(
            edition.as_bytes(),
            &mut image,
            &mut validation,
        )
        .unwrap();
        let admitted =
            anomalous_program_flow::class_twins::admit(&image[..size], 1, &mut validation).unwrap();
        assert_eq!(admitted.profile(), 18);

        let mut workspace = Box::new(execution_workspace::new());
        for (frames, instructions) in [(1, 14), (2, 17)] {
            let mut sink = recorder::default();
            let budget = limits {
                frames,
                ..limits::default()
            };
            let result = execute(&admitted, budget, &mut workspace, &mut sink);
            assert_eq!(result.outcome, Err(error::frame_limit));
            assert_eq!(result.statistics.instructions, instructions);
            assert_eq!(result.statistics.console_calls, 1);
            assert_eq!(sink.output, b"hello ");
            assert_cleared(&workspace);
        }

        let mut sink = recorder::default();
        let budget = limits {
            frames: 3,
            ..limits::default()
        };
        let result = execute(&admitted, budget, &mut workspace, &mut sink);
        assert_eq!(result.outcome, Ok(7));
        assert_eq!(result.statistics.console_calls, 4);
        assert_eq!(sink.output, b"hello 12\n12\n99\n");
        assert_cleared(&workspace);
    });
}

#[test]
fn disjoint_base_views_share_one_object_with_separate_fields_and_dispatch() {
    with_storage(|| {
        let layouts = r#"struct sample::reader
    level: i64
end struct
struct sample::tagged
    tag: String
end struct
struct sample::joined
    bonus: i64
    tag: String
    level: i64
end struct
class sample::reader 0
    method read_level sample::reader::read_level "sample::reader" "i64" 1 0 0
end class
class sample::tagged 0
    method tag_of sample::tagged::tag_of "sample::tagged" "text" 0 0 0
end class
class sample::joined 0
    base sample::reader
    base sample::tagged
    method read_level sample::joined::read_level "sample::joined" "i64" 1 0 0
    method identity sample::joined::identity "sample::joined" "text" 0 0 0
end class"#;
        let mut methods = helper(
            "sample::reader::read_level",
            "(self: sample::reader)",
            "i64",
            "STORE_LOCAL self\nLOAD_LOCAL self\nGET_FIELD level\nRET",
        );
        methods.push_str(&helper(
            "sample::tagged::tag_of",
            "(self: sample::tagged)",
            "text",
            "STORE_LOCAL self\nLOAD_LOCAL self\nGET_FIELD tag\nRET",
        ));
        methods.push_str(&helper(
            "sample::joined::read_level",
            "(self: sample::joined)",
            "i64",
            "STORE_LOCAL self\nLOAD_LOCAL self\nGET_FIELD level\n\
             LOAD_LOCAL self\nGET_FIELD bonus\nADD i64\nRET",
        ));
        methods.push_str(&helper(
            "sample::joined::identity",
            "(self: sample::joined)",
            "text",
            "STORE_LOCAL self\nLOAD_LOCAL self\nCALL_METHOD sample::joined tag_of 1\nRET",
        ));
        let edition = source_with_layouts(
            "NEW_STRUCT sample::joined\nPUSH_CONST 40\nSET_FIELD bonus\nSTORE_LOCAL full\n\
             LOAD_LOCAL full\nCLASS_UPCAST sample::reader\nSTORE_LOCAL first\n\
             LOAD_LOCAL full\nCLASS_UPCAST sample::tagged\nSTORE_LOCAL second\n\
             LOAD_LOCAL first\nPUSH_CONST 9\nSET_FIELD level\nPOP\n\
             LOAD_LOCAL second\nPUSH_CONST_STR S0\nPUSH_CONST_STR S1\nSTR_CONCAT\nSET_FIELD tag\nPOP\n\
             LOAD_LOCAL first\nCALL_METHOD sample::reader read_level 1\nCALL println 1\n\
             LOAD_LOCAL full\nCALL_METHOD sample::joined identity 1\nCALL println 1\n\
             LOAD_LOCAL second\nCALL_METHOD sample::tagged tag_of 1\nCALL println 1\n\
             LOAD_LOCAL full\nGET_FIELD level\nRET",
            &methods,
            layouts,
        );
        let mut validation = Box::new(validation_workspace::new());
        let mut image = vec![0; maximum_image_bytes];
        let size = anomalous_program_flow::disjoint_classes::encode(
            edition.as_bytes(),
            &mut image,
            &mut validation,
        )
        .unwrap();
        let admitted =
            anomalous_program_flow::disjoint_classes::admit(&image[..size], 1, &mut validation)
                .unwrap();
        assert_eq!(admitted.profile(), 19);

        let program = admitted.program();
        let layouts = program.record_layouts();
        let level = layouts[0].field_ids()[0];
        let tag = layouts[1].field_ids()[0];
        let bonus = layouts[2].field_ids()[0];
        let mut workspace = Box::new(execution_workspace::new());
        let record = workspace.records.allocate(program, 2).unwrap();
        let reader = workspace.records.upcast(program, record, 0).unwrap();
        let tagged = workspace.records.upcast(program, record, 1).unwrap();
        for (view, hidden) in [
            (reader, tag),
            (tagged, level),
            (reader, bonus),
            (tagged, bonus),
        ] {
            assert!(matches!(
                workspace.records.get(program, view, hidden),
                Err(error::invalid_state)
            ));
        }
        for (view, other) in [(reader, 1), (tagged, 0)] {
            assert!(matches!(
                workspace.records.upcast(program, view, other),
                Err(error::invalid_state)
            ));
        }
        assert_eq!(
            workspace
                .records
                .set(program, reader, level, value::text("wrong")),
            Err(error::invalid_state)
        );
        assert_eq!(
            workspace
                .records
                .set(program, tagged, tag, value::integer(4)),
            Err(error::invalid_state)
        );
        assert!(matches!(
            workspace.records.get(program, record, level),
            Ok(value::integer(0))
        ));
        assert!(matches!(
            workspace.records.get(program, record, tag),
            Err(error::record_uninitialized)
        ));

        let mut sink = recorder::default();
        let result = execute(&admitted, limits::default(), &mut workspace, &mut sink);
        assert_eq!(result.outcome, Ok(9));
        assert_eq!(result.statistics.console_calls, 3);
        assert_eq!(sink.output, b"49\nhello world\nhello world\n");
        assert_cleared(&workspace);
    });
}

fn run(edition: &[u8], ceiling: u64, budget: limits, sink: &mut recorder) -> execution {
    let mut validation = Box::new(validation_workspace::new());
    let mut image = vec![0; maximum_image_bytes];
    let size = record::encode(edition, &mut image, &mut validation).unwrap();
    let admitted = record::admit(&image[..size], ceiling, &mut validation).unwrap();
    assert_eq!(admitted.profile(), 7);
    let mut workspace = Box::new(execution_workspace::new());
    let result = execute(&admitted, budget, &mut workspace, sink);
    assert_eq!(result.edition_identity, sha256(edition));
    assert!(
        sink.identities
            .iter()
            .all(|id| *id == result.edition_identity)
    );
    assert_cleared(&workspace);
    result
}

#[test]
fn shared_alias_mutation_keeps_defaults_and_all_i64_bits() {
    with_storage(|| {
        let edition = source(
            "NEW_STRUCT sample::point\nSTORE_LOCAL point\nLOAD_LOCAL point\nSTORE_LOCAL alias\nLOAD_LOCAL alias\nGET_FIELD y\nCONSOLE_WRITELN\nLOAD_LOCAL alias\nPUSH_CONST -9223372036854775808\nSET_FIELD x\nPUSH_CONST 9223372036854775807\nSET_FIELD y\nPOP\nLOAD_LOCAL point\nGET_FIELD x\nCONSOLE_WRITELN\nLOAD_LOCAL point\nGET_FIELD y\nRET",
            "",
        );
        let mut sink = recorder::default();
        assert_eq!(
            run(edition.as_bytes(), 1, limits::default(), &mut sink).outcome,
            Ok(i64::MAX)
        );
        assert_eq!(sink.output, b"0\n-9223372036854775808\n");
    });
}

#[test]
fn independent_allocations_do_not_alias_and_field_order_is_layout_specific() {
    with_storage(|| {
        let edition = source_with_layouts(
            "NEW_STRUCT sample::point\nPUSH_CONST 7\nSET_FIELD x\nSTORE_LOCAL first\nNEW_STRUCT sample::point\nSTORE_LOCAL second\nNEW_STRUCT sample::reverse\nPUSH_CONST 42\nSET_FIELD x\nPUSH_CONST 9\nSET_FIELD y\nSTORE_LOCAL reverse\nLOAD_LOCAL first\nGET_FIELD x\nCONSOLE_WRITELN\nLOAD_LOCAL second\nGET_FIELD x\nCONSOLE_WRITELN\nLOAD_LOCAL reverse\nGET_FIELD y\nCONSOLE_WRITELN\nLOAD_LOCAL reverse\nGET_FIELD x\nRET",
            "",
            "struct sample::point\n x: i64\n y: i64\nend struct\nstruct sample::reverse\n y: i64\n x: i64\nend struct",
        );
        let mut sink = recorder::default();
        assert_eq!(
            run(edition.as_bytes(), 1, limits::default(), &mut sink).outcome,
            Ok(42)
        );
        assert_eq!(sink.output, b"7\n0\n9\n");
    });
}

#[test]
fn direct_and_indirect_calls_share_mutation_and_return_owned_records() {
    with_storage(|| {
        let helpers = helper(
            "make",
            "",
            "sample::point",
            "NEW_STRUCT sample::point\nPUSH_CONST 7\nSET_FIELD x\nRET",
        ) + &helper(
            "mutate",
            "(point: sample::point, number: i64)",
            "sample::point",
            "STORE_LOCAL number\nSTORE_LOCAL point\nLOAD_LOCAL point\nLOAD_LOCAL number\nSET_FIELD x\nRET",
        );
        let edition = source(
            "PUSH_CONST 100\nCALL make 0\nSTORE_LOCAL point\nPUSH_FN_PTR mutate\nSTORE_LOCAL selected\nLOAD_LOCAL point\nPUSH_CONST 42\nCALL selected 2\nGET_FIELD x\nCONSOLE_WRITELN\nLOAD_LOCAL point\nGET_FIELD x\nADD i64\nRET",
            &helpers,
        );
        let mut sink = recorder::default();
        assert_eq!(
            run(edition.as_bytes(), 1, limits::default(), &mut sink).outcome,
            Ok(142)
        );
        assert_eq!(sink.output, b"42\n");
    });
}

#[test]
fn record_allocations_are_cumulative_even_after_pop_and_callee_return() {
    with_storage(|| {
        for (fields, count, expected) in [
            (0, 128, Ok(7)),
            (0, 129, Err(error::record_limit)),
            (32, 32, Ok(7)),
            (32, 33, Err(error::record_limit)),
        ] {
            let mut layout = String::from("struct sample::point\n");
            for field in 0..fields {
                layout.push_str(&format!(" f{field}: i64\n"));
            }
            layout.push_str("end struct");
            let helpers = helper("make", "", "sample::point", "NEW_STRUCT sample::point\nRET");
            let body = format!(
                "PUSH_CONST 99\nCONSOLE_WRITELN\n{}PUSH_CONST 7\nRET",
                "CALL make 0\nPOP\n".repeat(count)
            );
            let edition = source_with_layouts(&body, &helpers, &layout);
            let mut sink = recorder::default();
            assert_eq!(
                run(edition.as_bytes(), 1, limits::default(), &mut sink).outcome,
                expected
            );
            assert_eq!(sink.output, b"99\n");
        }
    });
}

#[test]
fn record_fault_budget_and_service_paths_scrub_every_arena() {
    with_storage(|| {
        for (tail, budget, refuse, expected) in [
            (
                "PUSH_CONST 1\nPUSH_CONST 0\nDIV i64\nRET",
                limits::default(),
                false,
                error::division_by_zero,
            ),
            (
                "LABEL forever\nJMP forever",
                limits {
                    instructions: 40,
                    ..limits::default()
                },
                false,
                error::instruction_limit,
            ),
            (
                "PUSH_CONST 42\nCONSOLE_WRITELN\nPUSH_CONST 0\nRET",
                limits::default(),
                true,
                error::service,
            ),
            (
                "PUSH_CONST 42\nCONSOLE_WRITELN\nPUSH_CONST 0\nRET",
                limits {
                    output_bytes: 1,
                    ..limits::default()
                },
                false,
                error::output_limit,
            ),
        ] {
            let edition = source(
                &format!(
                    "NEW_STRUCT sample::point\nPUSH_CONST 99\nSET_FIELD x\nSTORE_LOCAL point\nPUSH_CONST_STR S0\nPUSH_CONST_STR S1\nSTR_CONCAT\nNEW_ARRAY_LITERAL 1 text\nSTORE_LOCAL items\nPUSH_FN_PTR target\nSTORE_LOCAL selected\n{tail}"
                ),
                &helper("target", "", "i64", "PUSH_CONST 0\nRET"),
            );
            let mut sink = recorder {
                refuse,
                ..recorder::default()
            };
            let result = run(edition.as_bytes(), 1, budget, &mut sink);
            assert_eq!(result.outcome, Err(expected));
            assert!(result.line > 0);
            assert!(sink.output.is_empty());
        }
    });
}

#[test]
fn record_creation_preflights_stack_capacity_with_a_preserved_caller_prefix() {
    with_storage(|| {
        let helpers = helper("make", "", "void", "NEW_STRUCT sample::point\nPOP\nRET");
        for existing in [0, maximum_records] {
            let body = format!(
                "{}{}CALL make 0\n{}PUSH_CONST 0\nRET",
                "NEW_STRUCT sample::point\nPOP\n".repeat(existing),
                "PUSH_CONST 1\n".repeat(maximum_values),
                "POP\n".repeat(maximum_values),
            );
            let edition = source(&body, &helpers);
            assert_eq!(
                run(
                    edition.as_bytes(),
                    0,
                    limits::default(),
                    &mut recorder::default()
                )
                .outcome,
                Err(error::stack_limit)
            );
        }
    });
}

#[test]
fn recursive_record_mutation_obeys_frame_limit_and_scrubs_on_return() {
    with_storage(|| {
        let helpers = helper(
            "recur",
            "(point: sample::point)",
            "i64",
            "STORE_LOCAL point\nLOAD_LOCAL point\nLOAD_LOCAL point\nGET_FIELD x\nPUSH_CONST 1\nADD i64\nSET_FIELD x\nSTORE_LOCAL point\nLOAD_LOCAL point\nCALL recur 1\nRET",
        );
        let edition = source("NEW_STRUCT sample::point\nCALL recur 1\nRET", &helpers);
        assert_eq!(
            run(
                edition.as_bytes(),
                0,
                limits::default(),
                &mut recorder::default()
            )
            .outcome,
            Err(error::frame_limit)
        );
    });
}

#[test]
fn last_nominal_type_and_global_field_id_remain_addressable() {
    with_storage(|| {
        let mut layouts = String::new();
        for index in 0..64 {
            layouts.push_str(&format!("struct record_{index}\n"));
            for field in 0..4 {
                layouts.push_str(&format!(" field_{}: i64\n", index * 4 + field));
            }
            layouts.push_str("end struct\n");
        }
        let edition = source_with_layouts(
            "NEW_STRUCT record_63\nPUSH_CONST 42\nSET_FIELD field_255\nGET_FIELD field_255\nRET",
            "",
            &layouts,
        );
        assert_eq!(
            run(
                edition.as_bytes(),
                0,
                limits::default(),
                &mut recorder::default()
            )
            .outcome,
            Ok(42)
        );
    });
}

#[cfg(feature = "host_conformance")]
#[test]
fn reused_workspace_drops_nominal_layouts_aliases_and_mutation_between_editions() {
    with_storage(|| {
        let editions = [
            source(
                "NEW_STRUCT sample::point\nPUSH_CONST 42\nSET_FIELD x\nGET_FIELD x\nRET",
                "",
            ),
            source_with_layouts(
                "NEW_STRUCT other\nGET_FIELD y\nRET",
                "",
                "struct other\n y: i64\nend struct",
            ),
        ];
        let mut validation = Box::new(validation_workspace::new());
        let mut workspace = Box::new(execution_workspace::new());
        for (edition, expected) in editions.iter().zip([42, 0]) {
            let checked = anomalous_program_flow::conformance::validate_record(
                edition.as_bytes(),
                0,
                &mut validation,
            )
            .unwrap();
            assert_eq!(checked.profile(), 7);
            assert_eq!(
                crate::conformance::execute(
                    &checked,
                    limits::default(),
                    &mut workspace,
                    &mut recorder::default()
                )
                .outcome,
                Ok(expected)
            );
            assert_cleared(&workspace);
        }
    });
}
