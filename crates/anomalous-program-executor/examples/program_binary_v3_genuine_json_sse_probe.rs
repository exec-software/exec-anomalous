//! Run production admission for bounded Antimatter JSON-over-SSE in binary NIL v3.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::flow;
use anomalous_program_flow::{binary_v3::genuine_json_sse, error, validation_workspace};
use anomalous_program_manifest::sha256;

#[path = "support/flow_receipt.rs"]
#[allow(dead_code)]
mod probe;

fn encode(edition: &[u8], image: &mut [u8]) -> Result<usize, error> {
    let mut scratch = vec![0; genuine_json_sse::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    genuine_json_sse::encode(edition, image, &mut scratch, &mut validation)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) =
        probe::input_with_limit(genuine_json_sse::maximum_edition_bytes)?;
    let mut image = vec![0; genuine_json_sse::maximum_image_bytes];
    let mut scratch = vec![0; genuine_json_sse::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let admitted = encode(&edition, &mut image).and_then(|length| {
        genuine_json_sse::admit(&image[..length], ceiling, &mut scratch, &mut validation)
    });
    let admitted = match admitted {
        Ok(admitted) => admitted,
        Err(error) => {
            probe::refused("admission_refused", error);
            return Ok(());
        }
    };

    let identity = sha256(&edition);
    assert_eq!(admitted.profile(), genuine_json_sse::derivation_profile);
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
