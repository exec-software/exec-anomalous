//! Exercise host-only program-owned memory through packaged admission.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::flow;
use anomalous_program_flow::{owned_memory, typed_faults, validation_workspace};
use anomalous_program_manifest::{error, maximum_image_bytes, sha256};

#[path = "support/flow_receipt.rs"]
mod probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) = probe::input()?;
    let mut image = vec![0; maximum_image_bytes];
    let length = {
        let mut scratch = vec![0; owned_memory::maximum_decoded_bytes];
        let mut validation = Box::new(validation_workspace::new());
        match owned_memory::encode(&edition, &mut image, &mut scratch, &mut validation) {
            Ok(length) => length,
            Err(error) => {
                probe::refused("admission_refused", error);
                return Ok(());
            }
        }
    };
    let image = &image[..length];
    {
        let mut scratch = vec![0; typed_faults::maximum_decoded_bytes];
        let mut validation = Box::new(validation_workspace::new());
        assert!(matches!(
            typed_faults::admit(image, 0, &mut scratch, &mut validation),
            Err(error::profile)
        ));
    }
    let mut scratch = vec![0; owned_memory::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let admitted = match owned_memory::admit(image, ceiling, &mut scratch, &mut validation) {
        Ok(admitted) => admitted,
        Err(error) => {
            probe::refused("admission_refused", error);
            return Ok(());
        }
    };
    assert_eq!(admitted.profile(), owned_memory::derivation_profile);
    assert_eq!(admitted.edition(), edition);
    assert_eq!(admitted.identity(), sha256(&edition));
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    let result = flow::execute(&admitted, budget, &mut workspace, &mut output);
    assert_eq!(result.edition_identity, admitted.identity());
    probe::report(admitted.program(), result, &output);
    Ok(())
}
