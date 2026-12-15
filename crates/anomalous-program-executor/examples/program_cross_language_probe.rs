//! Run profile 17 production admission on a host edition.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_executor::flow;
use anomalous_program_flow::{cross_language, validation_workspace};
use anomalous_program_manifest::maximum_image_bytes;

#[path = "support/flow_receipt.rs"]
mod probe;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (edition, ceiling, budget) = probe::input()?;
    let mut validation = Box::new(validation_workspace::new());
    let mut image = vec![0; maximum_image_bytes];
    let admitted = match cross_language::encode(&edition, &mut image, &mut validation)
        .and_then(|length| cross_language::admit(&image[..length], ceiling, &mut validation))
    {
        Ok(admitted) => admitted,
        Err(error) => {
            probe::refused("admission_refused", error);
            return Ok(());
        }
    };
    let mut workspace = Box::new(flow::execution_workspace::new());
    let mut output = probe::recorder::default();
    let result = flow::execute(&admitted, budget, &mut workspace, &mut output);
    probe::report(admitted.program(), result, &output);
    Ok(())
}
