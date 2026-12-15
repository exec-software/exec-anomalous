//! Run raw validation for scoped monotonic clock reads in binary NIL v3.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::{conformance, flow};
use anomalous_program_flow::{
    binary_v3::monotonic_clock, conformance::validate_binary_v3_monotonic_clock,
    validation_workspace,
};
use anomalous_program_manifest::sha256;

#[path = "support/clock_probe.rs"]
mod clock_probe;
#[path = "support/flow_receipt.rs"]
#[allow(dead_code)]
mod probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) =
        probe::input_with_limit(monotonic_clock::maximum_edition_bytes)?;
    let mut scratch = vec![0; monotonic_clock::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let checked = match validate_binary_v3_monotonic_clock(
        &edition,
        ceiling,
        &mut scratch,
        &mut validation,
    ) {
        Ok(checked) => checked,
        Err(error) => {
            clock_probe::refused("validation_refused", error);
            return Ok(());
        }
    };

    let identity = sha256(&edition);
    assert_eq!(checked.profile(), monotonic_clock::derivation_profile);
    assert_eq!(checked.edition(), edition);
    assert_eq!(checked.identity(), identity);
    assert_eq!(checked.granted_services(), checked.required_services());
    assert_eq!(checked.granted_services() & !ceiling, 0);

    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    let mut clock = clock_probe::provider::from_environment()?;
    let result = if clock.enabled() {
        conformance::execute_with_clock(&checked, budget, &mut workspace, &mut output, &mut clock)
    } else {
        conformance::execute(&checked, budget, &mut workspace, &mut output)
    };
    assert_eq!(result.edition_identity, identity);
    clock_probe::report(
        checked.program(),
        result,
        &output,
        &clock,
        checked.required_services(),
        checked.granted_services(),
    );
    Ok(())
}
