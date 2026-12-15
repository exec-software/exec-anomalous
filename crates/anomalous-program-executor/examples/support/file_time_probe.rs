#![allow(non_upper_case_globals)]

use std::{env, fmt::Write};

use anomalous_program_executor::{execution, file_error, file_provider, file_request, file_scope};
use anomalous_program_flow::program;

use super::probe;

const fixture_leaf: &str = "matrix-file-time-fixture.txt";
const first_stamp: i64 = 1_700_000_000_000;

#[derive(PartialEq, Eq)]
enum mode {
    forward,
    absent,
    refused,
    other_leaf,
}

pub(super) struct provider {
    mode: mode,
    content: Option<Vec<u8>>,
    modified_at: i64,
    requests: Vec<request_receipt>,
}

struct request_receipt {
    operation: &'static str,
    sequence: usize,
    identity: [u8; 32],
    content: Vec<u8>,
}

impl provider {
    pub(super) fn from_environment() -> Result<Self, Box<dyn std::error::Error>> {
        let configured =
            env::var("ANOMALOUS_PROBE_FILE_MODE").unwrap_or_else(|_| String::from("forward"));
        let mode = match configured.as_str() {
            "forward" => mode::forward,
            "absent" => mode::absent,
            "refused" => mode::refused,
            "other-leaf" => mode::other_leaf,
            _ => return Err("unknown file probe mode".into()),
        };
        Ok(Self {
            mode,
            content: None,
            modified_at: first_stamp - 10,
            requests: Vec::new(),
        })
    }

    pub(super) fn scope(&self) -> Option<file_scope<'static>> {
        match self.mode {
            mode::absent => None,
            mode::other_leaf => Some(file_scope::new("other-fixture.txt").expect("valid leaf")),
            _ => Some(file_scope::new(fixture_leaf).expect("valid leaf")),
        }
    }

    fn record(
        &mut self,
        operation: &'static str,
        request: file_request<'_>,
        content: &[u8],
    ) -> Result<(), file_error> {
        assert_eq!(request.sequence(), self.requests.len() + 1);
        assert_eq!(request.leaf(), fixture_leaf);
        self.requests.push(request_receipt {
            operation,
            sequence: request.sequence(),
            identity: request.edition_identity(),
            content: content.to_vec(),
        });
        if self.mode == mode::refused {
            return Err(file_error::refused);
        }
        Ok(())
    }

    pub(super) fn report(
        &self,
        program: &program<'_>,
        result: execution,
        output: &probe::recorder,
        required: u64,
        granted: u64,
    ) {
        let mut requests = String::new();
        for receipt in &self.requests {
            assert_eq!(receipt.identity, result.edition_identity);
            if !requests.is_empty() {
                requests.push(',');
            }
            write!(
                requests,
                "{{\"sequence\":{},\"operation\":\"{}\",\"leaf\":\"{fixture_leaf}\",\"edition_sha256\":\"",
                receipt.sequence,
                receipt.operation,
            )
            .expect("write to String");
            for byte in receipt.identity {
                write!(requests, "{byte:02x}").expect("write to String");
            }
            requests.push_str("\",\"content_hex\":\"");
            for byte in &receipt.content {
                write!(requests, "{byte:02x}").expect("write to String");
            }
            requests.push_str("\"}");
        }
        let present = self.content.is_some();
        probe::report_with_fields(
            program,
            result,
            output,
            format_args!(
                ",\"required_services\":{required},\"granted_services\":{granted},\"time_requests\":[],\"file_requests\":[{requests}],\"file_present\":{present}"
            ),
        );
    }
}

impl file_provider for provider {
    fn modified_at(&mut self, request: file_request<'_>) -> Result<i64, file_error> {
        self.record("modified_at", request, &[])?;
        self.content
            .as_ref()
            .map(|_| self.modified_at)
            .ok_or(file_error::not_found)
    }

    fn size(&mut self, request: file_request<'_>) -> Result<u64, file_error> {
        self.record("size", request, &[])?;
        self.content
            .as_ref()
            .map(|content| content.len() as u64)
            .ok_or(file_error::not_found)
    }

    fn write_text(&mut self, request: file_request<'_>, content: &[u8]) -> Result<(), file_error> {
        self.record("write_text", request, content)?;
        self.content = Some(content.to_vec());
        self.modified_at += 10;
        Ok(())
    }

    fn delete(&mut self, request: file_request<'_>) -> Result<bool, file_error> {
        self.record("delete", request, &[])?;
        Ok(self.content.take().is_some())
    }
}
