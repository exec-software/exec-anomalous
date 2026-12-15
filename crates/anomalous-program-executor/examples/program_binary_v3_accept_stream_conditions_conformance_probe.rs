//! Run raw validation for bounded SSE accept-stream conditions in binary NIL v3.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::{conformance, flow};
use anomalous_program_flow::{
    binary_v3::accept_stream_conditions, conformance::validate_binary_v3_accept_stream_conditions,
    validation_workspace,
};
use anomalous_program_manifest::sha256;

#[path = "support/flow_receipt.rs"]
mod probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) = probe::input()?;
    let mut scratch = vec![0; accept_stream_conditions::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let checked = match validate_binary_v3_accept_stream_conditions(
        &edition,
        ceiling,
        &mut scratch,
        &mut validation,
    ) {
        Ok(checked) => checked,
        Err(error) => {
            probe::refused("validation_refused", error);
            return Ok(());
        }
    };

    let identity = sha256(&edition);
    assert_eq!(checked.profile(), 34);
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
