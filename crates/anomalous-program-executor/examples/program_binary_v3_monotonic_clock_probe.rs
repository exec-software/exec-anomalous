//! Run production admission for scoped monotonic clock reads in binary NIL v3.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::flow;
use anomalous_program_flow::{binary_v3::monotonic_clock, error, validation_workspace};
use anomalous_program_manifest::sha256;

#[path = "support/clock_probe.rs"]
mod clock_probe;
#[path = "support/flow_receipt.rs"]
#[allow(dead_code)]
mod probe;

fn encode(edition: &[u8], image: &mut [u8]) -> Result<usize, error> {
    let mut scratch = vec![0; monotonic_clock::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    monotonic_clock::encode(edition, image, &mut scratch, &mut validation)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) =
        probe::input_with_limit(monotonic_clock::maximum_edition_bytes)?;
    let mut image = vec![0; monotonic_clock::maximum_image_bytes];
    let mut scratch = vec![0; monotonic_clock::maximum_decoded_bytes];
    let mut validation = Box::new(validation_workspace::new());
    let admitted = encode(&edition, &mut image).and_then(|length| {
        monotonic_clock::admit(&image[..length], ceiling, &mut scratch, &mut validation)
    });
    let admitted = match admitted {
        Ok(admitted) => admitted,
        Err(error) => {
            clock_probe::refused("admission_refused", error);
            return Ok(());
        }
    };

    let identity = sha256(&edition);
    assert_eq!(admitted.profile(), monotonic_clock::derivation_profile);
    assert_eq!(admitted.edition(), edition);
    assert_eq!(admitted.identity(), identity);
    assert_eq!(admitted.granted_services(), admitted.required_services());
    assert_eq!(admitted.granted_services() & !ceiling, 0);

    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    let mut clock = clock_probe::provider::from_environment()?;
    let result = if clock.enabled() {
        flow::execute_with_clock(&admitted, budget, &mut workspace, &mut output, &mut clock)
    } else {
        flow::execute(&admitted, budget, &mut workspace, &mut output)
    };
    assert_eq!(result.edition_identity, identity);
    clock_probe::report(
        admitted.program(),
        result,
        &output,
        &clock,
        admitted.required_services(),
        admitted.granted_services(),
    );
    Ok(())
}
