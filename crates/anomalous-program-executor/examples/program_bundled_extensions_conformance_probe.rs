//! Exercise host-only bounded bundled extensions through raw edition validation.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::{conformance, flow};
use anomalous_program_flow::{
    bundled_extensions, conformance::validate_bundled_extensions, validation_workspace,
};
use anomalous_program_manifest::sha256;

#[path = "support/flow_receipt.rs"]
#[allow(dead_code)]
mod probe;

#[path = "support/time_probe.rs"]
mod time_probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) =
        probe::input_with_limit(bundled_extensions::maximum_edition_bytes)?;
    let mut scratch = vec![0; bundled_extensions::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let checked =
        match validate_bundled_extensions(&edition, ceiling, &mut scratch, &mut validation) {
            Ok(checked) => checked,
            Err(error) => {
                time_probe::refused("validation_refused", error);
                return Ok(());
            }
        };
    assert_eq!(checked.profile(), bundled_extensions::derivation_profile);
    assert_eq!(checked.edition(), edition);
    assert_eq!(checked.identity(), sha256(&edition));
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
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
