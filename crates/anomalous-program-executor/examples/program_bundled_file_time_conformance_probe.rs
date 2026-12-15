//! Exercise host-only bounded bundled file time through raw edition validation.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::{conformance, flow};
use anomalous_program_flow::{
    bundled_file_time, conformance::validate_bundled_file_time, validation_workspace,
};
use anomalous_program_manifest::{authority, sha256};

#[path = "support/flow_receipt.rs"]
#[allow(dead_code)]
mod probe;

#[path = "support/time_probe.rs"]
mod time_probe;

#[path = "support/entropy_probe.rs"]
mod entropy_probe;

#[path = "support/file_time_probe.rs"]
mod file_time_probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) =
        probe::input_with_limit(bundled_file_time::maximum_edition_bytes)?;
    let mut scratch = vec![0; bundled_file_time::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let checked = match validate_bundled_file_time(&edition, ceiling, &mut scratch, &mut validation)
    {
        Ok(checked) => checked,
        Err(error) => {
            time_probe::refused("validation_refused", error);
            return Ok(());
        }
    };
    assert_eq!(checked.profile(), bundled_file_time::derivation_profile);
    assert_eq!(checked.edition(), edition);
    assert_eq!(checked.identity(), sha256(&edition));
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    if checked.required_services() & authority::file_time != 0 {
        let mut file = file_time_probe::provider::from_environment()?;
        let result = if let Some(scope) = file.scope() {
            conformance::execute_with_file(
                &checked,
                budget,
                &mut workspace,
                &mut output,
                scope,
                &mut file,
            )
        } else {
            conformance::execute(&checked, budget, &mut workspace, &mut output)
        };
        assert_eq!(result.edition_identity, checked.identity());
        file.report(
            checked.program(),
            result,
            &output,
            checked.required_services(),
            checked.granted_services(),
        );
        return Ok(());
    }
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
