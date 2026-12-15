//! Run raw validation for bounded Antimatter JSON-over-SSE in binary NIL v3.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::{conformance, flow};
use anomalous_program_flow::{
    binary_v3::genuine_json_sse, conformance::validate_binary_v3_genuine_json_sse,
    validation_workspace,
};
use anomalous_program_manifest::sha256;

#[path = "support/flow_receipt.rs"]
#[allow(dead_code)]
mod probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) =
        probe::input_with_limit(genuine_json_sse::maximum_edition_bytes)?;
    let mut scratch = vec![0; genuine_json_sse::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let checked =
        match validate_binary_v3_genuine_json_sse(&edition, ceiling, &mut scratch, &mut validation)
        {
            Ok(checked) => checked,
            Err(error) => {
                probe::refused("validation_refused", error);
                return Ok(());
            }
        };

    let identity = sha256(&edition);
    assert_eq!(checked.profile(), genuine_json_sse::derivation_profile);
    assert_eq!(checked.edition(), edition);
    assert_eq!(checked.identity(), identity);
    assert_eq!(checked.granted_services(), checked.required_services());
    assert_eq!(checked.granted_services() & !ceiling, 0);

    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    let result = conformance::execute(&checked, budget, &mut workspace, &mut output);
    assert_eq!(result.edition_identity, identity);
    probe::report(checked.program(), result, &output);
    Ok(())
}
