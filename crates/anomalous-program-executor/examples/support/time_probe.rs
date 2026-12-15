use anomalous_program_executor::{
    clock_request, execution, service_error, sleep_request, time_provider,
};
use anomalous_program_flow::program;
use anomalous_program_manifest::error;
use std::{env, fmt::Write};

use super::probe;

struct attempt {
    identity: [u8; 32],
    sequence: usize,
    duration: Option<i64>,
}

pub(super) struct provider {
    samples: [i64; 2],
    reads: usize,
    requests: Vec<attempt>,
    refused: Option<usize>,
    enabled: bool,
}

impl provider {
    pub(super) fn from_environment() -> Result<Self, Box<dyn std::error::Error>> {
        let mode = match env::var("ANOMALOUS_PROBE_TIME_MODE") {
            Ok(mode) => mode,
            Err(env::VarError::NotPresent) => "forward".to_owned(),
            Err(error) => return Err(error.into()),
        };
        let mut result = Self {
            samples: [1_700_000_000_000, 1_700_000_000_010],
            reads: 0,
            requests: Vec::new(),
            refused: None,
            enabled: true,
        };
        match mode.as_str() {
            "forward" => {}
            "backwards" => result.samples.reverse(),
            "negative" => result.samples = [-10, -1],
            "refuse-first" => result.refused = Some(1),
            "refuse-second" => result.refused = Some(2),
            "refuse-third" => result.refused = Some(3),
            "absent" => result.enabled = false,
            _ => return Err("unknown time probe mode".into()),
        }
        Ok(result)
    }

    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }

    fn observe(&mut self, attempt: attempt) -> Result<(), service_error> {
        assert_eq!(attempt.sequence, self.requests.len() + 1);
        let refuse = self.refused == Some(attempt.sequence);
        self.requests.push(attempt);
        if refuse {
            return Err(service_error::refused);
        }
        Ok(())
    }
}

impl time_provider for provider {
    fn read_wall_clock(&mut self, request: clock_request) -> Result<i64, service_error> {
        self.observe(attempt {
            identity: request.edition_identity(),
            sequence: request.sequence(),
            duration: None,
        })?;
        let sample = self
            .samples
            .get(self.reads)
            .copied()
            .ok_or(service_error::refused)?;
        self.reads += 1;
        Ok(sample)
    }

    fn sleep(&mut self, request: sleep_request) -> Result<(), service_error> {
        self.observe(attempt {
            identity: request.edition_identity(),
            sequence: request.sequence(),
            duration: Some(request.milliseconds()),
        })
    }
}

pub(super) fn refused(status: &str, error: error) {
    probe::refused_with_fields(
        status,
        error,
        format_args!(",\"required_services\":null,\"granted_services\":null,\"time_requests\":[]"),
    );
}

pub(super) fn report(
    program: &program<'_>,
    result: execution,
    output: &probe::recorder,
    time: &provider,
    required: u64,
    granted: u64,
) {
    let mut requests = String::new();
    for (index, request) in time.requests.iter().enumerate() {
        assert_eq!(request.identity, result.edition_identity);
        if index != 0 {
            requests.push(',');
        }
        let kind = if request.duration.is_some() {
            "sleep"
        } else {
            "wall_clock_read"
        };
        write!(
            requests,
            "{{\"kind\":\"{kind}\",\"sequence\":{},\"edition_sha256\":\"",
            request.sequence
        )
        .expect("write to String");
        for byte in request.identity {
            write!(requests, "{byte:02x}").expect("write to String");
        }
        requests.push('"');
        if let Some(duration) = request.duration {
            write!(requests, ",\"milliseconds\":{duration}").expect("write to String");
        }
        requests.push('}');
    }
    probe::report_with_fields(
        program,
        result,
        output,
        format_args!(
            ",\"required_services\":{required},\"granted_services\":{granted},\"time_requests\":[{requests}]"
        ),
    );
}
