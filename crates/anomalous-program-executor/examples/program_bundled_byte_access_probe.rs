//! Exercise host-only bounded bundled byte and character access through packaged admission.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::flow;
use anomalous_program_flow::{bundled_byte_access, bundled_stdlib_map, validation_workspace};
use anomalous_program_manifest::{error, sha256};

#[path = "support/flow_receipt.rs"]
#[allow(dead_code)]
mod probe;

#[path = "support/time_probe.rs"]
mod time_probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) =
        probe::input_with_limit(bundled_byte_access::maximum_edition_bytes)?;
    let mut image = vec![0; bundled_byte_access::maximum_image_bytes];
    let length = {
        let mut scratch = vec![0; bundled_byte_access::maximum_decoded_bytes];
        let mut validation = Box::new(validation_workspace::new());
        match bundled_byte_access::encode(&edition, &mut image, &mut scratch, &mut validation) {
            Ok(length) => length,
            Err(error) => {
                time_probe::refused("admission_refused", error);
                return Ok(());
            }
        }
    };
    let image = &image[..length];
    {
        let mut scratch = vec![0; bundled_stdlib_map::maximum_decoded_bytes];
        let mut validation = Box::new(validation_workspace::new());
        let expected = if length > bundled_stdlib_map::maximum_image_bytes {
            error::image
        } else {
            error::profile
        };
        assert!(matches!(
            bundled_stdlib_map::admit(image, 0, &mut scratch, &mut validation),
            Err(error) if error == expected
        ));
    }
    let mut scratch = vec![0; bundled_byte_access::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let admitted = match bundled_byte_access::admit(image, ceiling, &mut scratch, &mut validation) {
        Ok(admitted) => admitted,
        Err(error) => {
            time_probe::refused("admission_refused", error);
            return Ok(());
        }
    };
    assert_eq!(admitted.profile(), bundled_byte_access::derivation_profile);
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
