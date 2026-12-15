use std::env;
use std::fmt::Write;

use anomalous_program_executor::{entropy_provider, entropy_request, execution, service_error};
use anomalous_program_flow::program;

use super::probe;

enum mode {
    forward,
    absent,
    refused,
    short,
    overlong,
    singleton_retry,
    singleton_exhausted,
}

pub(super) struct provider {
    mode: mode,
    requests: Vec<entropy_request>,
}

impl provider {
    pub(super) fn from_environment() -> Result<Self, Box<dyn std::error::Error>> {
        let configured =
            env::var("ANOMALOUS_PROBE_ENTROPY_MODE").unwrap_or_else(|_| String::from("forward"));
        let mode = match configured.as_str() {
            "forward" => mode::forward,
            "absent" => mode::absent,
            "refused" => mode::refused,
            "short" => mode::short,
            "overlong" => mode::overlong,
            "singleton-retry" => mode::singleton_retry,
            "singleton-exhausted" => mode::singleton_exhausted,
            _ => return Err("unknown entropy probe mode".into()),
        };
        Ok(Self {
            mode,
            requests: Vec::new(),
        })
    }

    pub(super) fn enabled(&self) -> bool {
        !matches!(self.mode, mode::absent)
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
        for (index, request) in self.requests.iter().enumerate() {
            let identity = request.edition_identity();
            assert_eq!(identity, result.edition_identity);
            if index != 0 {
                requests.push(',');
            }
            write!(
                requests,
                "{{\"sequence\":{},\"byte_count\":{},\"edition_sha256\":\"",
                request.sequence(),
                request.byte_count(),
            )
            .expect("write to String");
            for byte in identity {
                write!(requests, "{byte:02x}").expect("write to String");
            }
            requests.push_str("\"}");
        }
        probe::report_with_fields(
            program,
            result,
            output,
            format_args!(
                ",\"required_services\":{required},\"granted_services\":{granted},\"time_requests\":[],\"entropy_requests\":[{requests}]"
            ),
        );
    }
}

impl entropy_provider for provider {
    fn fill(
        &mut self,
        request: entropy_request,
        output: &mut [u8],
    ) -> Result<usize, service_error> {
        let sequence = request.sequence();
        assert_eq!(sequence, self.requests.len() + 1);
        assert_eq!(request.byte_count(), output.len());
        self.requests.push(request);
        match self.mode {
            mode::refused => return Err(service_error::refused),
            mode::short => {
                output.fill(0xff);
                return Ok(output.len() - 1);
            }
            mode::overlong => return Ok(output.len() + 1),
            mode::singleton_retry if sequence == 3 => output.fill(0xff),
            mode::singleton_exhausted if sequence >= 3 => output.fill(0xff),
            _ => {
                for (index, byte) in output.iter_mut().enumerate() {
                    *byte = (sequence as u8).wrapping_add((index as u8).wrapping_mul(127));
                }
            }
        }
        Ok(output.len())
    }
}
