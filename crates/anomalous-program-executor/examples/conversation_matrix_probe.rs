//! Offline differential runner for scripts/verify_conversation_matrix.py.
//! Outputs and inputs belong in the caller's private temporary directory.
#![allow(non_camel_case_types)]

use anomalous_native_runtime::{
    conversation_update::reconcile, renderer_bridge::maximum_persistence_body_bytes,
};
use anomalous_program_executor::{
    console_request, console_sink, error,
    flow::{self, execute_conversation_save, execution_workspace, limits},
    service_error,
};
use anomalous_program_flow::{
    authority,
    preference_response::{conversation, conversation_save as save},
    validation_workspace,
};
use std::{
    env, fs,
    io::{self, BufRead},
    path::Path,
};

#[derive(Default)]
struct capture(Vec<u8>);

impl console_sink for capture {
    fn write(&mut self, request: console_request<'_>) -> Result<(), service_error> {
        assert_eq!(request.sequence(), 1);
        assert_eq!(request.edition_identity(), save::edition_digest);
        assert!(self.0.is_empty());
        self.0.extend_from_slice(request.bytes());
        Ok(())
    }
}

fn verify(directory: &Path) {
    let edition = fs::read(directory.join("save-text.nil")).unwrap();
    let mut validation = validation_workspace::new();
    let mut image = vec![0; save::maximum_image_bytes];
    // A changed edition must fail before even the package header is filled.
    let mut changed = edition.clone();
    changed[0] ^= 1;
    assert!(save::encode(&changed, &mut image, &mut validation).is_err());
    assert!(image.iter().all(|byte| *byte == 0));
    let size = save::encode(&edition, &mut image, &mut validation).unwrap();
    image.truncate(size);
    let grant = authority::console_write;
    assert!(save::admit(&image, 0, &mut validation).is_err());
    assert!(
        save::admit(
            &image,
            grant | authority::conversation_state_read,
            &mut validation
        )
        .is_err()
    );
    assert!(conversation::admit(&image, grant, &mut validation).is_err());
    let admitted = save::admit(&image, grant, &mut validation).unwrap();
    assert_eq!(admitted.required_services(), grant);
    assert_eq!(admitted.program().instructions().len(), 2206);
    fs::write(directory.join("save.re"), &image).unwrap();

    let mut workspace = execution_workspace::new();
    let mut output = capture::default();
    let budget = limits {
        instructions: flow::maximum_conversation_save_steps,
        frames: flow::maximum_frames,
        output_bytes: flow::maximum_conversation_save_bytes,
    };
    // Generic console execution cannot supply input to this edition.
    let denied = flow::execute(&admitted, limits::default(), &mut workspace, &mut output);
    assert_eq!(denied.outcome, Err(error::service));
    let oversized = vec![b' '; flow::maximum_conversation_save_patch_bytes + 1];
    for (current, patch) in [
        (Some(&b""[..]), &b"{}"[..]),
        (Some(&oversized[..]), b"{}"),
        (None, &oversized[..]),
        (None, b"\xff"),
        (None, b"{}\0"),
    ] {
        let denied = execute_conversation_save(
            &admitted,
            budget,
            &mut workspace,
            &mut output,
            current,
            patch,
        );
        assert!(denied.outcome.is_err());
        assert_eq!(denied.statistics.instructions, 0);
    }
    let exhausted = execute_conversation_save(
        &admitted,
        limits {
            instructions: 1,
            ..budget
        },
        &mut workspace,
        &mut output,
        None,
        b"{}",
    );
    assert_eq!(exhausted.outcome, Err(error::instruction_limit));
    assert!(output.0.is_empty());

    // All vectors contain compact single-line JSON. Empty current means absent.
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (current, patch) = line.split_once('\t').unwrap();
        let current = (!current.is_empty()).then_some(current.as_bytes());
        output.0.clear();
        let result = execute_conversation_save(
            &admitted,
            budget,
            &mut workspace,
            &mut output,
            current,
            patch.as_bytes(),
        );
        let status = result.outcome.unwrap();
        assert_eq!(result.statistics.console_calls, 1);
        // The independent Rust reference has the previous bridge's limits.
        // The Python runner compares both SDK editions on every vector.
        if current.is_none_or(|bytes| bytes.len() <= 4096)
            && patch.len() <= maximum_persistence_body_bytes
            && output.0.len() <= maximum_persistence_body_bytes - 21
        {
            let mut expected = [0; 4096];
            match reconcile(current, patch.as_bytes(), &mut expected) {
                Ok(len) => {
                    assert_eq!(status, 0);
                    assert_eq!(output.0, expected[..len]);
                }
                Err(_) => assert_eq!(status, 42),
            }
        }
        println!(
            "{status}\t{}\t{}",
            result.statistics.instructions,
            std::str::from_utf8(&output.0).unwrap()
        );
    }
}

fn main() {
    let path = env::args_os().nth(1).expect("private working directory");
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || verify(Path::new(&path)))
        .unwrap()
        .join()
        .unwrap();
}
