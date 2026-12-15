//! Exercise host-only bounded bundled entropy through packaged admission.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::flow;
use anomalous_program_flow::{bundled_entropy, telemetry_relay, validation_workspace};
use anomalous_program_manifest::{authority, error, sha256};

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
    let mut image = vec![0; bundled_entropy::maximum_image_bytes];
    let length = {
        let mut scratch = vec![0; bundled_entropy::maximum_decoded_bytes];
        let mut validation = Box::new(validation_workspace::new());
        match bundled_entropy::encode(&edition, &mut image, &mut scratch, &mut validation) {
            Ok(length) => length,
            Err(error) => {
                time_probe::refused("admission_refused", error);
                return Ok(());
            }
        }
    };
    let image = &image[..length];
    {
        let mut scratch = vec![0; telemetry_relay::maximum_decoded_bytes];
        let mut validation = Box::new(validation_workspace::new());
        let expected = if length > telemetry_relay::maximum_image_bytes {
            error::image
        } else {
            error::profile
        };
        assert!(matches!(
            telemetry_relay::admit(image, 0, &mut scratch, &mut validation),
            Err(error) if error == expected
        ));
    }
    let mut scratch = vec![0; bundled_entropy::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let admitted = match bundled_entropy::admit(image, ceiling, &mut scratch, &mut validation) {
        Ok(admitted) => admitted,
        Err(error) => {
            time_probe::refused("admission_refused", error);
            return Ok(());
        }
    };
    assert_eq!(admitted.profile(), bundled_entropy::derivation_profile);
    assert_eq!(admitted.edition(), edition);
    assert_eq!(admitted.identity(), sha256(&edition));
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    if admitted.required_services() & authority::entropy_read != 0 {
        let mut entropy = entropy_probe::provider::from_environment()?;
        let result = if entropy.enabled() {
            flow::execute_with_entropy(&admitted, budget, &mut workspace, &mut output, &mut entropy)
        } else {
            flow::execute(&admitted, budget, &mut workspace, &mut output)
        };
        assert_eq!(result.edition_identity, admitted.identity());
        entropy.report(
            admitted.program(),
            result,
            &output,
            admitted.required_services(),
            admitted.granted_services(),
        );
        return Ok(());
    }
    let mut time = time_probe::provider::from_environment()?;
    let result = if time.enabled() {
        flow::execute_with_time(&admitted, budget, &mut workspace, &mut output, &mut time)
    } else {
        flow::execute(&admitted, budget, &mut workspace, &mut output)
    };
    assert_eq!(result.edition_identity, admitted.identity());
    time_probe::report(
        admitted.program(),
        result,
        &output,
        &time,
        admitted.required_services(),
        admitted.granted_services(),
    );
    Ok(())
}
