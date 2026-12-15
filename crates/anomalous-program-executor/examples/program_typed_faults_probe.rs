//! Exercise host-only typed fault handling through packaged admission.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::flow;
use anomalous_program_flow::{typed_faults, validation_workspace};
use anomalous_program_manifest::{maximum_image_bytes, sha256};

#[path = "support/flow_receipt.rs"]
mod probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) = probe::input()?;
    let mut image = vec![0; maximum_image_bytes];
    let length = {
        let mut scratch = vec![0; typed_faults::maximum_decoded_bytes];
        let mut validation = Box::new(validation_workspace::new());
        match typed_faults::encode(&edition, &mut image, &mut scratch, &mut validation) {
            Ok(length) => length,
            Err(error) => {
                probe::refused("admission_refused", error);
                return Ok(());
            }
        }
    };
    let mut scratch = vec![0; typed_faults::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let admitted =
        match typed_faults::admit(&image[..length], ceiling, &mut scratch, &mut validation) {
            Ok(admitted) => admitted,
            Err(error) => {
                probe::refused("admission_refused", error);
                return Ok(());
            }
        };
    assert_eq!(admitted.profile(), typed_faults::derivation_profile);
    assert_eq!(admitted.edition(), edition);
    assert_eq!(admitted.identity(), sha256(&edition));
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    let result = flow::execute(&admitted, budget, &mut workspace, &mut output);
    assert_eq!(result.edition_identity, admitted.identity());
    probe::report(admitted.program(), result, &output);
    Ok(())
}
