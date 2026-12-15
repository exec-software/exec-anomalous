//! Exercise host-only bounded bundled contracts through packaged admission.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::flow;
use anomalous_program_flow::{bundled_contracts, context_interop, validation_workspace};
use anomalous_program_manifest::{error, maximum_image_bytes, sha256};

#[path = "support/flow_receipt.rs"]
#[allow(dead_code)]
mod probe;

#[path = "support/time_probe.rs"]
mod time_probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) =
        probe::input_with_limit(bundled_contracts::maximum_edition_bytes)?;
    let mut image = vec![0; bundled_contracts::maximum_image_bytes];
    let length = {
        let mut scratch = vec![0; bundled_contracts::maximum_decoded_bytes];
        let mut validation = Box::new(validation_workspace::new());
        match bundled_contracts::encode(&edition, &mut image, &mut scratch, &mut validation) {
            Ok(length) => length,
            Err(error) => {
                time_probe::refused("admission_refused", error);
                return Ok(());
            }
        }
    };
    let image = &image[..length];
    {
        let mut scratch = vec![0; context_interop::maximum_decoded_bytes];
        let mut validation = Box::new(validation_workspace::new());
        let expected = if length > maximum_image_bytes {
            error::image
        } else {
            error::profile
        };
        assert!(matches!(
            context_interop::admit(image, 0, &mut scratch, &mut validation),
            Err(error) if error == expected
        ));
    }
    let mut scratch = vec![0; bundled_contracts::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let admitted = match bundled_contracts::admit(image, ceiling, &mut scratch, &mut validation) {
        Ok(admitted) => admitted,
        Err(error) => {
            time_probe::refused("admission_refused", error);
            return Ok(());
        }
    };
    assert_eq!(admitted.profile(), bundled_contracts::derivation_profile);
    assert_eq!(admitted.edition(), edition);
    assert_eq!(admitted.identity(), sha256(&edition));
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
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
