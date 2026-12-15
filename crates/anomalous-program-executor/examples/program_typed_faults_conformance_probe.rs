//! Exercise host-only typed fault handling through raw edition validation.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::{conformance, flow};
use anomalous_program_flow::{
    conformance::validate_typed_faults, typed_faults, validation_workspace,
};
use anomalous_program_manifest::sha256;

#[path = "support/flow_receipt.rs"]
mod probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) = probe::input()?;
    let mut scratch = vec![0; typed_faults::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let checked = match validate_typed_faults(&edition, ceiling, &mut scratch, &mut validation) {
        Ok(checked) => checked,
        Err(error) => {
            probe::refused("validation_refused", error);
            return Ok(());
        }
    };
    assert_eq!(checked.edition(), edition);
    assert_eq!(checked.identity(), sha256(&edition));
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    let result = conformance::execute(&checked, budget, &mut workspace, &mut output);
    assert_eq!(result.edition_identity, checked.identity());
    probe::report(checked.program(), result, &output);
    Ok(())
}
