//! Run production admission for bounded SSE accept-stream conditions in binary NIL v3.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::flow;
use anomalous_program_flow::{binary_v3::accept_stream_conditions, error, validation_workspace};
use anomalous_program_manifest::{maximum_image_bytes, sha256};

#[path = "support/flow_receipt.rs"]
mod probe;

fn encode(edition: &[u8], image: &mut [u8]) -> Result<usize, error> {
    let mut scratch = vec![0; accept_stream_conditions::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    accept_stream_conditions::encode(edition, image, &mut scratch, &mut validation)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) = probe::input()?;
    let mut image = vec![0; maximum_image_bytes];
    let mut scratch = vec![0; accept_stream_conditions::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let admitted = encode(&edition, &mut image).and_then(|length| {
        accept_stream_conditions::admit(&image[..length], ceiling, &mut scratch, &mut validation)
    });
    let admitted = match admitted {
        Ok(admitted) => admitted,
        Err(error) => {
            probe::refused("admission_refused", error);
            return Ok(());
        }
    };

    let identity = sha256(&edition);
    assert_eq!(admitted.profile(), 34);
    assert_eq!(admitted.edition(), edition);
    assert_eq!(admitted.identity(), identity);
    assert_eq!(admitted.granted_services(), admitted.required_services());
    assert_eq!(admitted.granted_services() & !ceiling, 0);

    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    let result = flow::execute(&admitted, budget, &mut workspace, &mut output);
    assert_eq!(result.edition_identity, identity);
    probe::report(admitted.program(), result, &output);
    Ok(())
}
