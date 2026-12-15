//! Run the bounded host binary v5 admission path or the prior text profile.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::flow;
use anomalous_program_flow::{
    admitted_program, binary_v5, choice_records, error, validation_workspace,
};
use anomalous_program_manifest::maximum_image_bytes;

#[path = "support/flow_receipt.rs"]
mod probe;

fn encode(edition: &[u8], image: &mut [u8], binary: bool) -> Result<usize, error> {
    let mut scratch = vec![0; binary_v5::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    if binary {
        binary_v5::encode(edition, image, &mut scratch, &mut validation)
    } else {
        choice_records::encode(edition, image, &mut validation)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) = probe::input()?;
    let binary = edition.starts_with(b"NIL\0");
    let mut image = vec![0; maximum_image_bytes];
    let mut scratch = vec![0; binary_v5::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let admitted: Result<admitted_program<'_, '_>, _> = encode(&edition, &mut image, binary)
        .and_then(|length| {
            let package = &image[..length];
            if binary {
                binary_v5::admit(package, ceiling, &mut scratch, &mut validation)
            } else {
                choice_records::admit(package, ceiling, &mut validation)
            }
        });
    let admitted = match admitted {
        Ok(admitted) => admitted,
        Err(error) => {
            probe::refused("admission_refused", error);
            return Ok(());
        }
    };
    assert_eq!(admitted.edition(), edition);
    assert_eq!(
        admitted.identity(),
        anomalous_program_manifest::sha256(&edition)
    );
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    let result = flow::execute(&admitted, budget, &mut workspace, &mut output);
    assert_eq!(result.edition_identity, admitted.identity());
    probe::report(admitted.program(), result, &output);
    Ok(())
}
