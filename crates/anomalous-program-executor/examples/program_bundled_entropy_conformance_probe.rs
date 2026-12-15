//! Exercise host-only bounded bundled entropy through raw edition validation.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::{conformance, flow};
use anomalous_program_flow::{
    bundled_entropy, conformance::validate_bundled_entropy, validation_workspace,
};
use anomalous_program_manifest::{authority, sha256};

#[path = "support/flow_receipt.rs"]
#[allow(dead_code)]
mod probe;

#[path = "support/time_probe.rs"]
mod time_probe;

#[path = "support/entropy_probe.rs"]
mod entropy_probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) =
        probe::input_with_limit(bundled_entropy::maximum_edition_bytes)?;
    let mut scratch = vec![0; bundled_entropy::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let checked = match validate_bundled_entropy(&edition, ceiling, &mut scratch, &mut validation) {
        Ok(checked) => checked,
        Err(error) => {
            time_probe::refused("validation_refused", error);
            return Ok(());
        }
    };
    assert_eq!(checked.profile(), bundled_entropy::derivation_profile);
    assert_eq!(checked.edition(), edition);
    assert_eq!(checked.identity(), sha256(&edition));
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    if checked.required_services() & authority::entropy_read != 0 {
        let mut entropy = entropy_probe::provider::from_environment()?;
        let result = if entropy.enabled() {
            conformance::execute_with_entropy(
                &checked,
                budget,
                &mut workspace,
                &mut output,
                &mut entropy,
            )
        } else {
            conformance::execute(&checked, budget, &mut workspace, &mut output)
        };
        assert_eq!(result.edition_identity, checked.identity());
        entropy.report(
            checked.program(),
            result,
            &output,
            checked.required_services(),
            checked.granted_services(),
        );
        return Ok(());
    }
    let mut time = time_probe::provider::from_environment()?;
    let result = if time.enabled() {
        conformance::execute_with_time(&checked, budget, &mut workspace, &mut output, &mut time)
    } else {
        conformance::execute(&checked, budget, &mut workspace, &mut output)
    };
    assert_eq!(result.edition_identity, checked.identity());
    time_probe::report(
        checked.program(),
        result,
        &output,
        &time,
        checked.required_services(),
        checked.granted_services(),
    );
    Ok(())
}
