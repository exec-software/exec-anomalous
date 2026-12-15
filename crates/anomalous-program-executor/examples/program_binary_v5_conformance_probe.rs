//! Run the bounded host binary v5 raw validation path or the prior text profile.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::{conformance, flow};
use anomalous_program_flow::{
    binary_v5,
    conformance::{validate_binary_v5, validate_choice_records},
    validation_workspace,
};

#[path = "support/flow_receipt.rs"]
mod probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) = probe::input()?;
    let mut scratch = vec![0; binary_v5::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let checked = if edition.starts_with(b"NIL\0") {
        validate_binary_v5(&edition, ceiling, &mut scratch, &mut validation)
    } else {
        validate_choice_records(&edition, ceiling, &mut validation)
    };
    let checked = match checked {
        Ok(checked) => checked,
        Err(error) => {
            probe::refused("validation_refused", error);
            return Ok(());
        }
    };
    assert_eq!(checked.edition(), edition);
    assert_eq!(
        checked.identity(),
        anomalous_program_manifest::sha256(&edition)
    );
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    let result = conformance::execute(&checked, budget, &mut workspace, &mut output);
    assert_eq!(result.edition_identity, checked.identity());
    probe::report(checked.program(), result, &output);
    Ok(())
}
